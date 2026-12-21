//! Limited clipboard protocol. The integrated server validates every palette
//! entry, the full footprint and the owner before any block can change.
use std::sync::{Arc, Mutex};
use mod_api::{
    BlockState, BlockUpdateFlags, ClientHost, GameMode, IPayloadContext, LevelRef, PayloadCodec,
    PayloadId, PlayerRef, Registrar, ServerHost, ToClient, ToServer,
};
use crate::{State, placement::{Bounds, Failure, History, Outcome, World},
            blueprint::{Blueprint,SOLIDS}, clipboard, scene::{Operation, Pos, Pose}};

const CHECK:i32=1;
const PLACE:i32=2;
const UNDO:i32=3;
const REDO:i32=4;
const PLACED:i32=10;
const READY:i32=11;
const OBSTACLE:i32=20;

#[derive(PayloadCodec)]
struct Packet {
    code:i32, serial:i64, dimension:String,
    x:i32, y:i32, z:i32, turn:i32, mirrored:bool, data:Vec<u8>,
}
impl Packet {
    fn pose(&self)->Option<Pose> { Pose::new([self.x,self.y,self.z],self.turn,self.mirrored) }
    fn op(&self)->Option<Operation> {
        match self.code {
            CHECK=>Some(Operation::Check), PLACE=>Some(Operation::Place),
            UNDO=>Some(Operation::Undo), REDO=>Some(Operation::Redo), _=>None,
        }
    }
}

type Journal=History<BlockState,LevelRef>;
static HISTORY:Mutex<Option<(u128,Journal)>>=Mutex::new(None);
static UP:Mutex<Option<ToServer<Packet>>>=Mutex::new(None);
static DOWN:Mutex<Option<ToClient<Packet>>>=Mutex::new(None);

pub fn register(r:&mut dyn Registrar, state:Arc<Mutex<State>>) {
    let (up,down)=r.payload_handlers().registrar("3").optional().play_bidirectional_typed(
        PayloadId("finterlab:arch".into()), receive,
        move |packet:Packet,cx:&mut dyn IPayloadContext|{
            let Ok(host)=cx.client_host() else {return Ok(());};
            if dimension(host).as_deref()!=Some(packet.dimension.as_str()) {return Ok(());}
            let Some(base)=packet.pose() else {return Ok(());};
            let mut view=state.lock().unwrap_or_else(|e|e.into_inner());
            let pose=view.active().map_or(base,|c|base.with_span(c.span));
            if packet.serial!=view.serial || view.scene.and_then(|s|s.pose())!=Some(pose) {
                return Ok(());
            }
            match packet.code {
                PLACED=>view.clear(),
                READY=>view.blocked=None,
                code if (OBSTACLE..OBSTACLE+SOLIDS as i32).contains(&code)=>{
                    let index=(code-OBSTACLE) as usize;
                    let at=match view.active() {
                        Some(clip)=>clip.cells(pose).nth(index).map(|c|c.0),
                        None=>pose.cells().get(index).map(|c|c.0),
                    };
                    view.blocked=at;
                }
                _=>{},
            }
            Ok(())
        }
    );
    *UP.lock().unwrap_or_else(|p|p.into_inner())=Some(up);
    *DOWN.lock().unwrap_or_else(|p|p.into_inner())=Some(down);
}

fn dimension(host:&dyn ClientHost)->Option<String> {
    let session=host.client_session();
    if !session.client_server()?.integrated_local {return None;}
    session.client_level()?.dimension().id(host).map(|s|s.to_string())
}

pub fn request(host:&mut dyn ClientHost, op:Operation, pose:Option<Pose>, serial:i64, clip:Option<&Blueprint>)
    -> Result<(),String>
{
    let dimension=dimension(host).ok_or("Abre un mundo local de un jugador en creativo.")?;
    let code=match op {
        Operation::Check=>CHECK, Operation::Place=>PLACE,
        Operation::Undo=>UNDO, Operation::Redo=>REDO,
    };
    if matches!(op,Operation::Check|Operation::Place) && pose.is_none() {
        return Err("Usa /flab all y espera a ver la vista completa.".into());
    }
    let data=pose.and(clip).map(Blueprint::pack).unwrap_or_default();
    let Pose{min:[x,y,z],turn,mirrored,..}=pose.unwrap_or_else(||Pose::new([0;3],0,false).unwrap());
    let packet=Packet{code,serial,dimension,x,y,z,turn:turn.into(),mirrored,data};
    let up=UP.lock().unwrap_or_else(|p|p.into_inner()).clone()
        .ok_or("El canal de FinterLab no está disponible.")?;
    up.send(host,&packet).map(drop).map_err(|e|format!("No se pudo enviar la solicitud ({e:?})."))
}

pub fn logout(id:u128) {
    let mut storage=HISTORY.lock().unwrap_or_else(|p|p.into_inner());
    if storage.as_ref().is_some_and(|(owner,_)|*owner==id) {*storage=None;}
}

struct Level<'a> {
    host:&'a mut dyn ServerHost,
    level:LevelRef,
    air:[Option<BlockState>;3],
    // Only lives for this synchronous main-thread operation. The game
    // cannot stream in another chunk or tick between these reads.
    loaded:std::cell::RefCell<std::collections::HashSet<Pos>>,
}

fn layer([x,y,z]:Pos)->Pos {[x.div_euclid(16),y,z.div_euclid(16)]}

impl World<BlockState> for Level<'_> {
    fn read(&self,p:Pos)->Option<BlockState> {
        let key=layer(p);
        if !self.loaded.borrow().contains(&key) {
            if !self.level.is_loaded(self.host,p) {return None;}
            self.loaded.borrow_mut().insert(key);
        }
        self.level.block_state(self.host,p)
    }
    fn set(&mut self,p:Pos,state:BlockState)->bool {
        let flags=BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE
            | BlockUpdateFlags::SKIP_ON_PLACE | BlockUpdateFlags::SKIP_BLOCK_ENTITY_SIDE_EFFECTS;
        matches!(self.level.set_block(self.host,p,state,flags),Ok(true))
    }
    fn air(&self,state:BlockState)->bool {self.air.contains(&Some(state))}
}

fn permitted(owner:bool, creative:bool, players:usize)->bool {
    owner && creative && players==1
}

fn execute(host:&mut dyn ServerHost,player:PlayerRef,packet:&Packet)
    -> Result<(String, Option<i32>), &'static str>
{
    let op=packet.op().ok_or("Acción desconocida.")?;
    if !permitted(player.is_singleplayer_owner(host),player.game_mode(host)==Some(GameMode::Creative),
                  host.players().server_players().len()) {
        return Err("Solo el dueño del mundo en creativo y sin otros jugadores puede editar.");
    }
    let level=player.level(host).ok_or("No hay un mundo activo.")?;
    let dim=player.dimension(host).ok_or("Dimensión no disponible.")?.to_string();
    if dim!=packet.dimension {return Err("Cambiaste de dimensión. Vuelve a usar /flab all.");}
    let pose=packet.pose().ok_or("Posición o giro no válido.")?;
    let bounds=Bounds{
        player:player.entity().bounding_box(host).ok_or("No se pudo ubicar al jugador.")?,
        border:level.world_border(host).ok_or("No se pudo leer el borde del mundo.")?,
    };
    let air=["minecraft:air","minecraft:cave_air","minecraft:void_air"].map(|s|host.block_state_id(s));
    let blocks=if !matches!(op,Operation::Check|Operation::Place) {
        Vec::new()
    } else if packet.data.is_empty() {
        let palette=pose.names().map(|name|host.block_state_id(name));
        let [Some(a),Some(b),Some(c),Some(d),Some(e)]=palette else {
            return Err("Falta un estado de bloque del arco en el registro.");
        };
        let states=[a,b,c,d,e];
        pose.cells().map(|(pos,m)|(pos,states[m])).to_vec()
    } else {
        let clip=Blueprint::unpack(&packet.data)?;
        let states=match clipboard::resolve(host,&clip,pose) {
            Ok(states)=>states,Err(message)=>return Ok((message,None)),
        };
        clip.cells(pose).map(|(pos,m)|(pos,states[m])).collect()
    };
    let mut world=Level{host,level,air,loaded:Default::default()};
    let id=player.uuid();
    // Main-thread payload. Never hold a Rust lock through a call back into Horizon.
    let mut journal=HISTORY.lock().unwrap_or_else(|p|p.into_inner()).take()
        .filter(|(uuid,_)|*uuid==id).map(|(_,j)|j).unwrap_or_default();
    let result=match op {
        Operation::Check|Operation::Place=>journal.place(&mut world,bounds,level,&blocks,op==Operation::Place),
        Operation::Undo|Operation::Redo=>journal.replay(&mut world,bounds,level,op),
    };
    *HISTORY.lock().unwrap_or_else(|p|p.into_inner())=Some((id,journal));
    let show=matches!(op,Operation::Place|Operation::Check);
    let (message,reply)=match result {
        Ok(Outcome{count,skipped})=>{
            let message=match op {
                Operation::Check=>format!("Zona lista · {count} por colocar · {skipped} ya coinciden. Usa /flab place."),
                Operation::Place if count==0=>"La construcción ya estaba completa. Historial sin cambios.".into(),
                Operation::Place=>format!("Plano colocado · {count} nuevos · {skipped} ya estaban. /flab undo"),
                Operation::Undo=>format!("Deshechos {count} · conservados {skipped}."),
                Operation::Redo=>format!("Rehechos {count} · conservados {skipped}."),
            };
            (message,show.then_some(if op==Operation::Place {PLACED} else {READY}))
        }
        Err(err)=>{
            let message=match err {
                Failure::Unavailable(_)=>"Fuera del mundo o zona sin cargar.",
                Failure::Obstacle(_)=>"Hay un bloque en el camino. Mueve la vista y prueba /flab check.",
                Failure::Overlap(_)=>"La construcción te atravesaría. Apártate e inténtalo de nuevo.",
                Failure::Distance(_)=>"Acércate a menos de 64 bloques de la construcción.",
                Failure::Reverted(_)=>"Falló una escritura. Se restauró la zona.",
                Failure::Incomplete(_)=>"Atención, no se pudo restaurar toda la zona. Revisa el mundo de prueba.",
                Failure::NoHistory=>"No hay más pasos en este historial de FinterLab.",
                Failure::WrongLevel=>"Vuelve a la dimensión de la última colocación.",
            };
            let marker=err.marker();
            let code=marker.and_then(|p|blocks.iter().position(|c|c.0==p))
                .map(|i|OBSTACLE+i as i32).filter(|_|show);
            let coords=marker.map(|[x,y,z]|format!(" ({x}, {y}, {z})")).unwrap_or_default();
            (format!("{message}{coords}"),code)
        }
    };
    Ok((message,reply))
}

fn receive(mut packet:Packet,cx:&mut dyn IPayloadContext)->Result<(),String> {
    let Ok(player)=cx.player() else {return Ok(());};
    let Ok(host)=cx.server_host() else {return Ok(());};
    let (message,ack)=execute(host,player,&packet).unwrap_or_else(|e|(e.into(),None));
    let _=player.tell(host,crate::line(message));
    if let Some(code)=ack {
        packet.code=code;
        packet.data.clear();
        let down=DOWN.lock().unwrap_or_else(|p|p.into_inner()).clone();
        // An absent visual acknowledgement must never replay a write.
        if let Some(token)=down {let _=token.reply(cx,&packet);}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_are_singleplayer_creative_only() {
        for owner in [false,true] {for creative in [false,true] {for n in 0..=2 {
            assert_eq!(permitted(owner,creative,n),(owner,creative,n)==(true,true,1));
        }}}
    }
    #[test]
    fn response_codes_and_invalid_pose_are_not_world_requests() {
        let mut p=Packet{code:PLACED,serial:5,dimension:"minecraft:overworld".into(),
                         x:-2,y:-60,z:7,turn:3,mirrored:true,data:vec![]};
        for code in [-1,0,PLACED,READY,OBSTACLE,OBSTACLE+14,i32::MAX] {p.code=code;assert_eq!(p.op(),None);}
        p.code=PLACE;
        assert_eq!(p.op(),Some(Operation::Place));
        assert_eq!(p.pose().unwrap().min,[-2,-60,7]);
        p.turn=24;
        assert!(p.pose().is_none());
    }

    #[test]
    fn typed_request_preserves_the_exact_ghost_for_every_orientation() {
        for turn in 0..24 { for mirrored in [false,true] {
            let p=Packet{code:PLACE,serial:42,dimension:"minecraft:overworld".into(),
                         x:25,y:-60,z:-7,turn,mirrored,data:vec![]};
            let wire=mod_api::encode_payload(&p,128).unwrap();
            let result=mod_api::decode_payload::<Packet>(&wire).unwrap();
            assert_eq!(result.op(),Some(Operation::Place));
            assert_eq!(result.serial,p.serial);
            assert_eq!(result.dimension,p.dimension);
            assert_eq!(result.pose().unwrap().cells(),p.pose().unwrap().cells());
            assert_eq!(result.pose().unwrap().names(),p.pose().unwrap().names());
        }}
    }

    #[test]
    fn clipboard_payload_rebuilds_identical_obstacle_indices() {
        let c=Blueprint::new([3,1,2],vec!["minecraft:stone".into()],vec![0,1,1,0,0,1]).unwrap();
        for turn in 0..24 {
            let p=Packet{code:CHECK,serial:4,dimension:"minecraft:overworld".into(),
                         x:-9,y:64,z:3,turn,mirrored:true,data:c.pack()};
            let wire=mod_api::encode_payload(&p,16384).unwrap();
            let received=mod_api::decode_payload::<Packet>(&wire).unwrap();
            let copy=Blueprint::unpack(&received.data).unwrap();
            let world=copy.cells(received.pose().unwrap()).collect::<Vec<_>>();
            let ghost=c.cells(p.pose().unwrap().with_span(c.span)).collect::<Vec<_>>();
            assert_eq!(world,ghost);
        }
    }

    #[test]
    fn chunk_layer_checks_do_not_cross_height_or_negative_chunk_boundaries() {
        assert_eq!(layer([-16,-53,15]),layer([-1,-53,0]));
        for p in [[-17,-53,0],[0,-53,0],[-1,-52,0],[-1,-53,-1],[-1,-53,16]] {
            assert_ne!(layer([-1,-53,0]),layer(p));
        }
    }
    #[test]
    fn larger_blueprint_survives_the_typed_channel() {
        let data=(0..2048).map(|i|if i%2==0 {1}else{0}).collect();
        let c=Blueprint::new([16,8,16],vec!["minecraft:stone".into()],data).unwrap();
        let p=Packet{code:PLACE,serial:42,dimension:"minecraft:overworld".into(),
                     x:-9,y:64,z:3,turn:1,mirrored:true,data:c.pack()};
        let wire=mod_api::encode_payload(&p,16384).unwrap();
        let received=mod_api::decode_payload::<Packet>(&wire).unwrap();
        assert_eq!(Blueprint::unpack(&received.data).unwrap(),c);
        assert_eq!(c.cells(received.pose().unwrap()).count(),1024);
    }
}
