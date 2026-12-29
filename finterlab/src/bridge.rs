//! Fragmented clipboard protocol. The integrated server validates every palette
//! entry, the full footprint and the owner before any block can change.
use std::sync::{Arc, Mutex};
use mod_api::{
    BlockState, BlockUpdateFlags, Compound, HostBlockStates, ClientHost, GameMode, IPayloadContext, LevelRef, PayloadCodec,
    PayloadId, PlayerRef, Registrar, ServerHost, ToClient, ToServer,
};
use crate::{State, placement::{Bounds, Failure, History, Outcome, Task, World, Write},
            blueprint::{Blueprint,Actor,Cargo,FLAGS,PARTS}, clipboard, scene::{Operation, Pos, Pose}};

const CHECK:i32=1;
const PLACE:i32=2;
const UNDO:i32=3;
const REDO:i32=4;
const PLACED:i32=10;
const READY:i32=11;
const PROGRESS:i32=12;
const CANCEL:i32=13;
const CANCEL_DENIED:i32=14;
const OBSTACLE:i32=20;
const FRAGMENT:i32=30;
const HANGING:i32=40;
const HANGING_RESULT:i32=41;
// A validated decoration occupies fewer than 400 bytes on the clipboard wire.
pub const HANGING_BATCH:usize=24;
static CAPTURE_SERIAL:Mutex<i64>=Mutex::new(0);
const CHUNK:usize=12_000;
const BUDGET:usize=4096;
const MAX_RETRIES:u8=100;
use crate::blueprint::MAX_PLAN;
use crate::lang::Language;

#[derive(PayloadCodec)]
struct Packet {
    code:i32, serial:i64, dimension:String,
    x:i32, y:i32, z:i32, turn:i32, mirrored:bool, overlay:bool, data:Vec<u8>,
}
impl Packet {
    fn reply(&self,code:i32)->Self {
        Self{code,serial:self.serial,dimension:self.dimension.clone(),x:self.x,y:self.y,z:self.z,
            turn:self.turn,mirrored:self.mirrored,overlay:self.overlay,data:vec![]}
    }
    fn matches(&self,other:&Self)->bool {
        self.serial==other.serial && self.dimension==other.dimension && self.pose()==other.pose()
    }
    fn pose(&self)->Option<Pose> { Pose::new([self.x,self.y,self.z],self.turn,self.mirrored) }
    fn op(&self)->Option<Operation> {
        match self.code {
            CHECK=>Some(Operation::Check), PLACE=>Some(Operation::Place),
            UNDO=>Some(Operation::Undo), REDO=>Some(Operation::Redo), _=>None,
        }
    }
}

type Journal=History<BlockState,LevelRef,Compound>;
struct Job {
    player:PlayerRef,
    task:Task<BlockState,LevelRef,Compound>,
    packet:Packet,
    paused:bool,
    pose:Pose,
    retired:Vec<u32>,
    sequence:u32,
    cancelling:bool,
    progress_failed:bool,
    incompatible:Option<String>,
}
struct Session {
    owner:u128,history:Journal,job:Option<Job>,partial:Option<(Packet,usize)>,
    latest:Option<i64>,
    // The SDK may explicitly refuse a send when the connection queue is full.
    // Retain a single unqueued response. Never replay a world edit.
    retry:Option<(PlayerRef,Packet,u8)>,
}
impl Session {
    fn new(owner:u128)->Self {
        Self{owner,history:Journal::default(),job:None,partial:None,retry:None,latest:None}
    }
    // One increasing serial per client action. Only a continuation may
    // reuse it. Never reply OBSTACLE to a duplicate of the active operation.
    fn admit(&mut self,p:&Packet)->bool {
        if let Some(last)=self.latest {
            if p.serial==last {
                let Some((part,_))=&self.partial else{return false};
                return p.code==FRAGMENT && part.matches(p) &&
                    fragment_offset(p).is_none_or(|at|at>=part.data.len());
            }
            if p.serial.wrapping_sub(last)<0 {return false;}
        }
        self.latest=Some(p.serial);
        true
    }
}
static SESSION:Mutex<Option<Session>>=Mutex::new(None);
static UPLOAD:Mutex<Option<(Packet,usize)>>=Mutex::new(None);
static UP:Mutex<Option<ToServer<Packet>>>=Mutex::new(None);
static DOWN:Mutex<Option<ToClient<Packet>>>=Mutex::new(None);

pub fn register(r:&mut dyn Registrar, state:Arc<Mutex<State>>) {
    let (up,down)=r.payload_handlers().registrar("9").optional().play_bidirectional_typed(
        PayloadId("finterlab:arch".into()), receive,
        move |packet:Packet,cx:&mut dyn IPayloadContext|{
            let Ok(host)=cx.client_host() else {return Ok(());};
            if dimension(host).as_deref()!=Some(packet.dimension.as_str()) {return Ok(());}
            if packet.code==HANGING_RESULT {
                let mut view=state.lock().unwrap_or_else(|e|e.into_inner());
                if let Some(job)=&mut view.capture {job.receive(packet.serial,&packet.data);}
                return Ok(());
            }
            let mut view=state.lock().unwrap_or_else(|e|e.into_inner());
            apply_reply(&mut view,&packet);
            Ok(())
        }
    );
    *UP.lock().unwrap_or_else(|p|p.into_inner())=Some(up);
    *DOWN.lock().unwrap_or_else(|p|p.into_inner())=Some(down);
}

fn apply_reply(view:&mut State,packet:&Packet) {
    // A Check preview can move before the server refuses its upload.
    if packet.code==OBSTACLE {stop_upload(packet.serial);}
    let Some(base)=packet.pose() else {return;};
    let pose=view.active().map_or(base,|c|base.with_span(c.span));
    if packet.serial!=view.serial || view.scene.and_then(|s|s.pose())!=Some(pose) {return;}
    match packet.code {
        PROGRESS=>view.progress(&packet.data),
        CANCEL_DENIED=>{
            if let Some(build)=&mut view.build {build.cancel_sent=false;}
        }
        PLACED=>view.clear(),
        READY=>view.blocked=None,
        OBSTACLE=>{
            view.stop_build();
            view.blocked=(packet.data.len()==12).then(||std::array::from_fn(|i|i32::from_le_bytes(
                packet.data[i*4..i*4+4].try_into().unwrap())));
        }
        _=>{},
    }
}

pub(crate) fn dimension(host:&dyn ClientHost)->Option<String> {
    let session=host.client_session();
    if !session.client_server()?.integrated_local {return None;}
    session.client_level()?.dimension().id(host).map(|s|s.to_string())
}

pub fn request(host:&mut dyn ClientHost, op:Operation, pose:Option<Pose>, serial:i64, clip:Option<&Blueprint>, overlay:bool)
    -> Result<(),String>
{
    let lang=crate::language(host);
    let dimension=dimension(host).ok_or(lang.text("Abre un mundo local de un jugador en creativo.","Open a local single-player world in creative."))?;
    let code=match op {
        Operation::Check=>CHECK, Operation::Place=>PLACE,
        Operation::Undo=>UNDO, Operation::Redo=>REDO,
    };
    if matches!(op,Operation::Check|Operation::Place) && pose.is_none() {
        return Err(lang.text("Usa /flab all y espera a ver la vista completa.","Use /flab all and wait for the full preview.").into());
    }
    if uploading(){
        return Err(lang.text("Ya se está enviando un plano.","A plan is already being sent.").into());
    }
    let data=pose.and(clip).map(|b|b.pack_limited(MAX_PLAN)).transpose()?.unwrap_or_default();
    let Pose{min:[x,y,z],turn,mirrored,..}=pose.unwrap_or_else(||Pose::new([0;3],0,false).unwrap());
    let packet=Packet{code,serial,dimension,x,y,z,turn:turn.into(),mirrored,overlay,data};
    if packet.data.len()<=CHUNK {return send(host,&packet);}
    let first=fragment(&packet,0);
    send(host,&first)?;
    *UPLOAD.lock().unwrap_or_else(|e|e.into_inner())=Some((packet,CHUNK));
    Ok(())
}
fn send(host:&mut dyn ClientHost,p:&Packet)->Result<(),String>{
    let up=UP.lock().unwrap_or_else(|e|e.into_inner()).clone().ok_or("Canal no disponible.")?;
    up.send(host,p).map(drop).map_err(|e|format!("No se pudo enviar el plano · {e:?}"))
}
pub fn request_hanging(host:&mut dyn ClientHost,min:Pos,ids:&[u128])->Result<i64,String>{
    let dimension=dimension(host).ok_or("No hay mundo local.")?;
    let mut next=CAPTURE_SERIAL.lock().unwrap_or_else(|e|e.into_inner());
    *next=next.wrapping_add(1);
    let serial=*next;
    drop(next);
    let [x,y,z]=min;
    let data=ids.iter().flat_map(|id|id.to_le_bytes()).collect();
    send(host,&Packet{code:HANGING,serial,dimension,x,y,z,turn:0,mirrored:false,overlay:false,data})?;
    Ok(serial)
}

fn hanging_detail(kind:&str,nbt:&Compound,min:Pos)->Option<crate::blueprint::Decoration>{
    use crate::blueprint::Decoration;
    use mod_api::Tag;
    let Tag::IntArray(p)=nbt.get(&"block_pos".into())? else{return None};
    let &[x,y,z]=p.as_slice() else{return None};
    let anchor=[x.checked_sub(min[0])?,y.checked_sub(min[1])?,z.checked_sub(min[2])?];
    let byte=|k:&str|match nbt.get(&k.into())? {
        Tag::Byte(v)=>u8::try_from(*v).ok(),Tag::Int(v)=>u8::try_from(*v).ok(),_=>None
    };
    match kind {
        "minecraft:painting"=>{
            let Tag::String(v)=nbt.get(&"variant".into())? else{return None};
            Some(Decoration::Painting{anchor,facing:byte("facing")?,variant:v.to_string_lossy()})
        }
        "minecraft:item_frame"|"minecraft:glow_item_frame"=>{
            let item=match nbt.get(&"Item".into()) {
                None=>None,
                Some(Tag::Compound(m)) if m.is_empty()=>None,
                Some(Tag::Compound(m))=>{
                    let Tag::String(id)=m.get(&"id".into())? else{return None};
                    if !m.iter().all(|(k,v)|match (k.to_string_lossy().as_str(),v) {
                        ("id",_)|("count",Tag::Int(1))|("Count",Tag::Byte(1))=>true,
                        ("components",Tag::Compound(c))=>c.is_empty(),_=>false
                    }){return None;}
                    Some(id.to_string_lossy())
                }
                _=>return None,
            };
            let rotation=if nbt.contains_key(&"ItemRotation".into()){byte("ItemRotation")?}else{0};
            Some(Decoration::Frame{anchor,facing:byte("Facing")?,rotation,item})
        }
        _=>None,
    }
}
fn capture_hanging(host:&mut dyn ServerHost,level:LevelRef,p:PlayerRef,mut packet:Packet) {
    if packet.data.len()>HANGING_BATCH*16 || packet.data.len()%16!=0{return;}
    let min=[packet.x,packet.y,packet.z];
    let mut actors=Vec::new();
    for raw in packet.data.chunks_exact(16) {
        let Ok(id)=raw.try_into() else{continue};
        let Some(e)=level.entity_by_uuid(host,mod_api::EntityUuid(u128::from_le_bytes(id))) else{continue};
        if e.is_hanging(host)!=Some(true){continue;}
        let Some(world)=e.position(host) else{continue};
        let Some(kind)=e.kind(host).map(|k|k.id(host)) else{continue};
        let Some(detail)=e.nbt(host).and_then(|nbt|hanging_detail(&kind,&nbt,min)) else{continue};
        let pos=std::array::from_fn(|i|world[i]-f64::from(min[i]));
        let flags=u8::from(e.is_invisible(host)==Some(true))<<5;
        let actor=Actor{kind,pos,rot:e.rotation(host).unwrap_or_default(),flags,dye:None,pose:None,detail:Some(detail)};
        if actor.valid([60_000_000;3]){actors.push(actor);}
    }
    packet.code=HANGING_RESULT;
    packet.data.clear();
    Blueprint::pack_actors(&mut packet.data,&actors);
    let down=DOWN.lock().unwrap_or_else(|e|e.into_inner()).clone();
    if let Some(token)=down {let _=token.send(host,p,&packet);}
}
pub fn reset_upload(){*UPLOAD.lock().unwrap_or_else(|e|e.into_inner())=None;}
pub fn uploading()->bool {UPLOAD.lock().unwrap_or_else(|e|e.into_inner()).is_some()}
fn stop_upload(serial:i64) {
    let mut slot=UPLOAD.lock().unwrap_or_else(|e|e.into_inner());
    if slot.as_ref().is_some_and(|(p,_)|p.serial==serial){*slot=None;}
}

pub fn cancel(host:&mut dyn ClientHost,pose:Pose,serial:i64)->Result<(),String>{
    let dimension=dimension(host).ok_or("No hay un mundo activo.")?;
    let [x,y,z]=pose.min;
    send(host,&Packet{code:CANCEL,serial,dimension,x,y,z,turn:pose.turn.into(),
        mirrored:pose.mirrored,overlay:false,data:vec![]})?;
    stop_upload(serial);
    Ok(())
}
fn fragment(p:&Packet,at:usize)->Packet {
    let mut data=Vec::with_capacity(CHUNK+9);
    data.push(p.code as u8);
    data.extend((at as u32).to_le_bytes());
    data.extend((p.data.len() as u32).to_le_bytes());
    data.extend(&p.data[at..(at+CHUNK).min(p.data.len())]);
    Packet{code:FRAGMENT,serial:p.serial,dimension:p.dimension.clone(),x:p.x,y:p.y,z:p.z,
        turn:p.turn,mirrored:p.mirrored,overlay:p.overlay,data}
}
fn fragment_offset(p:&Packet)->Option<usize>{
    Some(u32::from_le_bytes(p.data.get(1..5)?.try_into().ok()?) as usize)
}
pub fn pump(host:&mut dyn ClientHost)->Option<i64> {
    let pending=UPLOAD.lock().unwrap_or_else(|e|e.into_inner()).take();
    let (p,mut at)=pending?;
    if dimension(host).as_deref()!=Some(&p.dimension) {
        let lang=crate::language(host);
        let _=host.chat_line(crate::line(lang.text("Transferencia cancelada al cambiar de dimensión.","Transfer cancelled after changing dimensions.").into()));
        return Some(p.serial);
    }
    for _ in 0..4 {
        if let Err(e)=send(host,&fragment(&p,at)) {
            // Never leave a half-sent plan blocking future requests.
            let lang=crate::language(host);
            let _=host.chat_line(crate::line(format!("{} · {}",lang.diagnostic(e),lang.text("Vuelve a enviar el plano.","Send the plan again."))));
            return Some(p.serial);
        }
        at+=CHUNK;
        if at>=p.data.len(){return None;}
    }
    *UPLOAD.lock().unwrap_or_else(|e|e.into_inner())=Some((p,at));
    None
}
fn assemble(partial:&mut Option<(Packet,usize)>,mut p:Packet)->Result<Option<Packet>,&'static str>{
    const BAD:&str="Transferencia interrumpida. Vuelve a enviar el plano.";
    // A rejected or interrupted transfer must not leave a resumable prefix.
    let previous=partial.take();
    if p.code!=FRAGMENT{return Ok(Some(p));}
    if p.data.len()<=9 || p.data.len()>CHUNK+9 {return Err(BAD);}
    p.code=p.data[0].into();
    if !matches!(p.code,CHECK|PLACE){return Err(BAD);}
    let at=u32::from_le_bytes(p.data[1..5].try_into().unwrap()) as usize;
    let total=u32::from_le_bytes(p.data[5..9].try_into().unwrap()) as usize;
    let payload=std::mem::take(&mut p.data);
    let mut whole=if at==0 {p} else {
        let (last,declared)=previous.ok_or(BAD)?;
        if p.serial!=last.serial || p.dimension!=last.dimension || p.pose()!=last.pose() ||
            last.overlay!=p.overlay || last.code!=p.code || last.data.len()!=at || declared!=total {return Err(BAD);}
        last
    };
    if at==0 && !(CHUNK+1..=MAX_PLAN).contains(&total){return Err(BAD);}
    let end=at.checked_add(payload.len()-9).ok_or(BAD)?;
    if end>total || (end<total && payload.len()!=CHUNK+9) {return Err(BAD);}
    if end>whole.data.capacity() {
        let target=whole.data.capacity().saturating_mul(2).max(end).min(total);
        whole.data.try_reserve_exact(target-whole.data.len()).map_err(|_|BAD)?;
    }
    whole.data.extend(&payload[9..]);
    if end==total {Ok(Some(whole))}
    else {*partial=Some((whole,total));Ok(None)}
}
pub fn logout(id:u128) {
    let mut storage=SESSION.lock().unwrap_or_else(|e|e.into_inner());
    if storage.as_ref().is_some_and(|s|s.owner==id) {*storage=None;}
}

struct Level<'a> {
    host:&'a mut dyn ServerHost,
    level:LevelRef,
    dimension:&'a str,
    air:[Option<BlockState>;3],
    // Only lives for this synchronous main-thread operation. The game
    // cannot stream in another chunk or tick between these reads.
    has_data:std::cell::RefCell<std::collections::HashMap<BlockState,bool>>,
    loaded:std::cell::RefCell<std::collections::HashSet<Pos>>,
}

fn layer([x,y,z]:Pos)->Pos {[x.div_euclid(16),y,z.div_euclid(16)]}

impl World<BlockState,Compound> for Level<'_> {
    fn read(&self,p:Pos)->Option<BlockState> {
        let key=layer(p);
        if !self.loaded.borrow().contains(&key) {
            if !self.level.is_loaded(self.host,p) {return None;}
            self.loaded.borrow_mut().insert(key);
        }
        self.level.block_state(self.host,p)
    }
    fn protected(&self,p:Pos,state:BlockState)->crate::placement::Result<bool> {
        if self.air(state){return Ok(false);}
        let cached=self.has_data.borrow().get(&state).copied();
        let has_data=match cached {
            Some(v)=>v,
            None=>{
                let value=self.host.block_states().has_block_entity(state).ok_or(Failure::Unavailable(p))?;
                self.has_data.borrow_mut().insert(state,value);
                value
            }
        };
        Ok(has_data)
    }
    fn metadata(&self,p:Pos,state:BlockState)->crate::placement::Result<Option<Compound>> {
        if !self.protected(p,state)? {return Ok(None);}
        // A placeholder may have no data until the first interaction.
        let Some(entity)=self.host.block_entity(self.level,p) else {return Ok(None)};
        entity.data(self.host).map(Some).ok_or(Failure::Unavailable(p))
    }
    fn restore(&mut self,p:Pos,data:&Compound)->bool {
        // Only a snapshot read by the integrated server can reach this path.
        let Some(entity)=self.host.block_entity(self.level,p) else{return false};
        if entity.data(self.host).as_ref()==Some(data){return true;}
        entity.replace_data(self.host,data.clone()).is_ok() &&
            entity.data(self.host).as_ref()==Some(data)
    }
    fn load_cargo(&mut self,p:Pos,c:&Cargo)->usize {
        let Some(entity)=self.host.block_entity(self.level,p) else{return c.units()};
        let (data,omitted)=cargo_data(c,|id|{
            let key=self.host.item_key(&mod_api::Identifier::parse(id).ok()?)?;
            self.host.max_stack_size(key)
        },|id|self.host.registry_entry("minecraft:loot_table",id).is_some());
        if data.is_empty() || entity.merge_data(self.host,data).is_err() {return c.units();}
        let Some(actual)=entity.data(self.host) else{return c.units()};
        // A successful merge may still normalize or discard individual slots.
        cargo_loss(c,&actual,omitted)
    }
    fn set(&mut self,p:Pos,state:BlockState)->bool {
        self.place(p,state)==Write::Applied
    }
    fn place(&mut self,p:Pos,state:BlockState)->Write {
        let flags=BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE
            | BlockUpdateFlags::SKIP_ON_PLACE | BlockUpdateFlags::SKIP_BLOCK_ENTITY_SIDE_EFFECTS;
        match self.level.set_block(self.host,p,state,flags) {
            Ok(true)=>Write::Applied,
            Ok(false)|Err(mod_api::LevelWriteError::InvalidState(_))=>Write::Refused,
            Err(_)=>Write::Failed,
        }
    }
    fn spawn(&mut self,a:&Actor)->Option<u128>{
        let id=self.host.summon(self.dimension,&a.kind,a.pos,spawn_data(a))?;
        let entity=self.host.entity(id)?;
        let uuid=entity.uuid(self.host);
        if uuid.is_none() || !cart_inventory(self.host,entity,a,false) {
            let _=entity.discard(self.host);
            return None;
        }
        uuid
    }
    fn remove_actor(&mut self,id:u128,a:&Actor)->bool{
        let Some(e)=self.level.entity_by_uuid(self.host,mod_api::EntityUuid(id)) else{return false;};
        if matches!(a.detail,Some(crate::blueprint::Decoration::Minecart{..})) {
            return cart_inventory(self.host,e,a,true);
        }
        e.discard(self.host)
    }
    fn air(&self,state:BlockState)->bool {self.air.contains(&Some(state))}
}

// Discarding an occupied cart drops its items. Check every slot (including
// empty ones) before extracting our own stacks; a failed edit aborts the
// inventory transaction and the cart is excluded from redo.
fn cart_inventory(host:&mut dyn ServerHost,entity:mod_api::EntityRef,a:&Actor,undo:bool)->bool {
    use mod_api::{HostTransaction,ItemResource,ItemStack,ENTITY_ITEMS};
    let Some(crate::blueprint::Decoration::Minecart{items,..})=&a.detail else{return !undo};
    if !undo && items.is_empty(){return true;}
    let Some(container)=entity.capability(host,&ENTITY_ITEMS,()) else{return false};
    let size=usize::from(crate::blueprint::cart_slots(&a.kind));
    if container.size(host)!=size {return false;}
    host.transaction(|host,tx|{
        let mut stacks=items.iter().peekable();
        for slot in 0..size {
            let amount=container.amount(host,slot);
            if !stacks.peek().is_some_and(|s|usize::from(s.slot)==slot) {
                if amount!=0{return Err(());}
                continue;
            }
            let s=stacks.next().ok_or(())?;
            let key=host.item_key(&mod_api::Identifier::parse(&s.id).map_err(|_|())?).ok_or(())?;
            let count=u32::from(s.count);
            if count>host.max_stack_size(key).ok_or(())? {return Err(());}
            let resource=ItemResource::of(&ItemStack::of(key));
            if undo {
                if amount!=count || container.resource(host,slot).as_ref()!=Some(&resource) ||
                    container.extract(host,tx,slot,&resource,count)!=count {return Err(());}
            }else if amount!=0 || container.insert(host,tx,slot,&resource,count)!=count {return Err(());}
        }
        if stacks.next().is_some() || (undo && !entity.discard(host)){return Err(());}
        Ok(())
    }).is_ok()
}

fn cargo_loss(c:&Cargo,actual:&Compound,omitted:usize)->usize {
        match c {
            Cargo::NamedChest{name,contents}=>{
                let missing=actual.get(&"CustomName".into())!=Some(&mod_api::Tag::String(name.as_str().into()));
                usize::from(missing)+contents.as_deref().map_or(0,|c|cargo_loss(c,actual,omitted))
            }
            Cargo::Loot(id,seed)=>{
                let table=actual.get(&"LootTable".into())==Some(&mod_api::Tag::String(id.as_str().into()));
                let stored=actual.get(&"LootTableSeed".into());
                usize::from(!table || !(stored==Some(&mod_api::Tag::Long(*seed)) || *seed==0 && stored.is_none()))
            }
            Cargo::Items(items)=>missing_stacks(actual,items).max(omitted),
            Cargo::Comparator(value)=>usize::from(
                actual.get(&"OutputSignal".into())!=Some(&mod_api::Tag::Int(i32::from(*value)))),
            Cargo::Crafter{disabled,items}=>{
                let expected=mod_api::Tag::IntArray(disabled_slots(*disabled));
                let missing=usize::from(actual.get(&"disabled_slots".into())!=Some(&expected));
                (missing+missing_stacks(actual,items)).max(omitted)
            }
            Cargo::Sign{front,back,waxed}=>{
                let sides=[("front_text",front),("back_text",back)];
                usize::from(sides.iter().any(|(key,side)|
                    actual.get(&(*key).into())!=Some(&sign_data(side))) ||
                    actual.get(&"is_waxed".into())!=Some(&mod_api::Tag::Byte(i8::from(*waxed))))
            }
        }
}

// Construct only whitelisted vanilla fields from validated portable data.
// Lookup happens on the server against the world's own item and loot registries.
fn disabled_slots(mask:u16)->Vec<i32>{(0i32..9).filter(|&n|mask&(1u16<<n)!=0).collect()}

fn sign_data(side:&crate::blueprint::SignSide)->mod_api::Tag{
    use mod_api::Tag;
    let mut data=Compound::new();
    data.insert("messages".into(),Tag::List(side.lines.iter().map(|l|Tag::String(l.as_str().into())).collect()));
    data.insert("color".into(),Tag::String(crate::blueprint::DYES[usize::from(side.dye)].into()));
    data.insert("has_glowing_text".into(),Tag::Byte(i8::from(side.glow)));
    Tag::Compound(data)
}
fn put_stacks(data:&mut Compound,stacks:&[crate::blueprint::Stack],max:impl Fn(&str)->Option<u32>)->usize{
    use mod_api::Tag;
    let mut omitted=0;
    let mut list=Vec::new();
    for s in stacks {
        if max(&s.id).is_none_or(|n|u32::from(s.count)>n){omitted+=1;continue;}
        let mut row=Compound::new();
        row.insert("Slot".into(),Tag::Byte(s.slot as i8));
        row.insert("id".into(),Tag::String(s.id.as_str().into()));
        row.insert("count".into(),Tag::Int(i32::from(s.count)));
        list.push(Tag::Compound(row));
    }
    if !list.is_empty(){data.insert("Items".into(),Tag::List(list));}
    omitted
}
fn missing_stacks(data:&Compound,items:&[crate::blueprint::Stack])->usize{
    use mod_api::Tag;
    let Some(Tag::List(list))=data.get(&"Items".into()) else{return items.len()};
    items.iter().filter(|s|!list.iter().any(|v|{
        let Tag::Compound(m)=v else{return false};
        m.get(&"Slot".into())==Some(&Tag::Byte(s.slot as i8)) &&
        m.get(&"id".into())==Some(&Tag::String(s.id.as_str().into())) &&
        match m.get(&"count".into()){Some(Tag::Int(n))=>*n==i32::from(s.count),None=>s.count==1,_=>false}
    })).count()
}

fn cargo_data(c:&Cargo,max:impl Fn(&str)->Option<u32>,exists:impl Fn(&str)->bool)->(Compound,usize){
    use mod_api::Tag;
    let mut data=Compound::new();
    let mut omitted=0;
    match c {
        Cargo::NamedChest{name,contents}=>{
            if let Some(contents)=contents {(data,omitted)=cargo_data(contents,max,exists);}
            data.insert("CustomName".into(),Tag::String(name.as_str().into()));
        }
        Cargo::Loot(id,seed)=>{
            if !exists(id){return (data,1);}
            data.insert("LootTable".into(),Tag::String(id.as_str().into()));
            data.insert("LootTableSeed".into(),Tag::Long(*seed));
        }
        Cargo::Items(stacks)=>omitted=put_stacks(&mut data,stacks,&max),
        Cargo::Comparator(signal)=>{
            data.insert("OutputSignal".into(),Tag::Int(i32::from(*signal)));
        }
        Cargo::Crafter{disabled,items}=>{
            data.insert("disabled_slots".into(),Tag::IntArray(disabled_slots(*disabled)));
            omitted=put_stacks(&mut data,items,&max);
        }
        Cargo::Sign{front,back,waxed}=>{
            data.insert("front_text".into(),sign_data(front));
            data.insert("back_text".into(),sign_data(back));
            data.insert("is_waxed".into(),Tag::Byte(i8::from(*waxed)));
        }
    }
    (data,omitted)
}

fn permitted(owner:bool, creative:bool, players:usize)->bool {
    owner && creative && players==1
}

fn spawn_data(a:&Actor)->mod_api::Compound {
    use mod_api::{Tag,Compound};
    let floats=|v:&[f32]|Tag::List(v.iter().map(|v|Tag::Float(v.to_bits())).collect());
    let mut nbt=Compound::new();
    if let Some(dye)=a.dye {
        nbt.insert("color".into(),Tag::String(crate::blueprint::DYES[usize::from(dye)].into()));
        nbt.insert("block_pos".into(),Tag::IntArray(a.pos.map(|x|x.floor() as i32).to_vec()));
    }
    use crate::blueprint::Decoration;
    let anchor_tag=|v:&[i32;3]|Tag::IntArray(v.to_vec());
    match &a.detail {
        Some(Decoration::Painting{anchor,facing,variant})=>{
            nbt.insert("block_pos".into(),anchor_tag(anchor));
            nbt.insert("facing".into(),Tag::Byte(*facing as i8));
            nbt.insert("variant".into(),Tag::String(variant.as_str().into()));
        }
        Some(Decoration::Frame{anchor,facing,rotation,item})=>{
            nbt.insert("block_pos".into(),anchor_tag(anchor));
            nbt.insert("Facing".into(),Tag::Byte(*facing as i8));
            nbt.insert("ItemRotation".into(),Tag::Byte(*rotation as i8));
            if let Some(id)=item {
                let mut it=Compound::new();
                it.insert("id".into(),Tag::String(id.as_str().into()));it.insert("count".into(),Tag::Int(1));
                nbt.insert("Item".into(),Tag::Compound(it));
            }
        }
        Some(Decoration::Minecart{name,..})=>if let Some(name)=name{nbt.insert("CustomName".into(),Tag::String(name.as_str().into()));},
        None=>{}
    }
    nbt.insert("Rotation".into(),floats(&a.rot));
    for (i,&key) in FLAGS.iter().enumerate() {
        if a.flags&(1<<i)!=0 {nbt.insert(key.into(),Tag::Byte(1));}
    }
    if let Some(p)=a.pose {
        let mut pose=Compound::new();
        for (key,angles) in PARTS.into_iter().zip(p){pose.insert(key.into(),floats(&angles));}
        nbt.insert("Pose".into(),Tag::Compound(pose));
    }
    nbt
}
// The integrated server shares Horizon's loaded language table. Only look
// up the locale when emitting feedback, never during block processing.
fn server_language(host:&dyn ServerHost)->Language {
    Language::from_code(host.translate("finterlab.language").as_deref())
}
fn validate(host:&dyn ServerHost,p:PlayerRef,dim:&str)->Result<LevelRef,&'static str>{
    if !permitted(p.is_singleplayer_owner(host),p.game_mode(host)==Some(GameMode::Creative),
        host.players().server_players().len()){
        return Err("Solo el dueño del mundo en creativo y sin otros jugadores puede editar.");
    }
    if p.dimension(host).is_none_or(|id|id.to_string()!=dim){return Err("Regresa a la dimensión de la edición.");}
    p.level(host).ok_or("No hay un mundo activo.")
}
fn problem(err:Failure)->&'static str {
    match err {
        Failure::Unavailable(_)=>"Fuera del mundo o zona sin cargar.",
        Failure::Contents(_)=>"Cambió el contenido de un bloque. Revísalo antes de deshacer.",
        Failure::Obstacle(_)=>"Hay un bloque en el camino. Activa Superponer en F8 o usa /flab overlay on.",
        Failure::Overlap(_)=>"La construcción te atravesaría. Apártate e inténtalo de nuevo.",
        Failure::Distance(_)=>"Posición del jugador no válida.",
        Failure::Reverted(_)=>"Falló una escritura. Se restauraron los cambios.",
        Failure::Incomplete(_)=>"No se pudo restaurar toda la zona. Revisa el mundo de prueba.",
        Failure::NoHistory=>"No hay más pasos en este historial de FinterLab.",
        Failure::WrongLevel=>"Vuelve a la dimensión de la última colocación.",
        Failure::Memory=>"No hay memoria disponible para esta edición.",
        Failure::Cancelled=>"Colocación cancelada. Se restauraron los cambios.",
    }
}
#[derive(Default)]
struct Exclusions { rejected:usize, omitted:usize, example:Option<String> }

fn compatible_cells<S:Copy>(clip:&Blueprint,pose:Pose,states:&[Option<(S,bool)>],
                            blocks:&mut Vec<(Pos,S)>)->Result<Exclusions,String> {
    if states.len()!=clip.palette.len(){return Err("Paleta de bloques incompleta.".into());}
    blocks.try_reserve_exact(clip.count).map_err(|_|"Sin memoria para la construcción.")?;
    let mut counts=Exclusions::default();
    for (pos,m) in clip.cells(pose) {
        if let Some((state,emptied))=states[m] {
            blocks.push((pos,state));
            counts.omitted+=usize::from(emptied);
        }else{
            counts.rejected+=1;
            counts.example.get_or_insert_with(||
                clip.palette[m].split('[').next().unwrap_or_default().chars().take(64).collect());
        }
    }
    for (&i,data) in &clip.cargo {
        if states[usize::from(clip.data[i])-1].is_none(){counts.omitted+=data.units();}
    }
    Ok(counts)
}

fn start(s:&mut Session,host:&mut dyn ServerHost,p:PlayerRef,packet:Packet)->Result<(),String> {
    let level=validate(host,p,&packet.dimension)?;
    if s.job.is_some() || s.retry.is_some(){return Err("Hay una edición en curso. Espera a que termine.".into());}
    let Some(mut packet)=assemble(&mut s.partial,packet)? else{return Ok(())};
    let op=packet.op().ok_or("Acción desconocida.")?;
    let mut pose=packet.pose().ok_or("Posición o giro no válido.")?;
    let mut actors=Vec::new();
    let mut blocks=Vec::new();
    let mut cargo=Default::default();
    let mut excluded=Exclusions::default();
    if matches!(op,Operation::Check|Operation::Place) {
        if packet.data.is_empty() {
            let states=pose.names().map(|name|host.block_state_id(name));
            for (pos,m) in pose.cells(){blocks.push((pos,states[m].ok_or("Falta un bloque del arco.")?));}
        }else{
            let clip=Blueprint::unpack(&packet.data)?;
            pose=pose.with_span(clip.span);
            packet.data=vec![];
            let states=clipboard::resolve(host,&clip,pose)?;
            excluded=compatible_cells(&clip,pose,&states,&mut blocks)?;
            cargo=clip.contents(pose);
            for a in &clip.actors {actors.push(a.transform(pose.with_span(clip.span))?);}
        }
    }else if !packet.data.is_empty(){return Err("Petición de historial no válida.".into());}
    let mut task=Task::new(&s.history,op,level,blocks,actors).map_err(problem)?;
    task.rejected=excluded.rejected;
    task.omitted=excluded.omitted;
    task.cargo=cargo;
    task.overlay=packet.overlay && matches!(op,Operation::Place|Operation::Check);
    s.job=Some(Job{player:p,task,packet,paused:false,pose,retired:vec![],sequence:0,cancelling:false,
        progress_failed:false,incompatible:excluded.example});
    advance(s,host);
    if op!=Operation::Place && s.job.is_some(){
        let lang=server_language(host);
        let _=p.tell(host,crate::line(lang.text("Edición en curso. Espera el resultado antes de salir.",
            "Edit in progress. Wait for the result before leaving.").into()));
    }
    Ok(())
}
fn notify(host:&mut dyn ServerHost,p:PlayerRef,packet:&Packet)->Result<(),mod_api::PayloadSendError> {
    let down=DOWN.lock().unwrap_or_else(|e|e.into_inner()).clone();
    down.ok_or_else(||mod_api::PayloadSendError::StaleToken(PayloadId("finterlab:arch".into())))?
        .send(host,p,packet).map(drop)
}
fn retry_budget(error:&mod_api::PayloadSendError,remaining:u8)->Option<u8>{
    match error {
        mod_api::PayloadSendError::Backpressure=>remaining.checked_sub(1),
        _=>None,
    }
}
fn flush(s:&mut Session,host:&mut dyn ServerHost)->bool {
    let Some((p,packet,remaining))=s.retry.take() else{return true;};
    match notify(host,p,&packet) {
        Ok(())=>true,
        Err(error)=>{
            if let Some(next)=retry_budget(&error,remaining) {
                s.retry=Some((p,packet,next));
                return false;
            }
            // Do not keep writing blind or indefinitely retry a stale token.
            // Restore confirmed blocks using the normal bounded transaction.
            if packet.code==PROGRESS && let Some(job)=s.job.as_mut(){
                job.progress_failed=true;
                job.cancelling=job.task.cancel() || job.cancelling;
            }
            let lang=server_language(host);
            let _=p.tell(host,crate::line(lang.text("Canal de edición interrumpido. Espera el resultado en el chat.",
                "Edit channel interrupted. Wait for the result in chat.").into()));
            true
        }
    }
}
fn send_progress(s:&mut Session,host:&mut dyn ServerHost){
    let Some(job)=&mut s.job else{return;};
    if job.task.op!=Operation::Place || job.progress_failed{return;}
    let counts=crate::progress::Counts::server(job.task.progress(),job.paused,job.cancelling);
    let mut response=job.packet.reply(PROGRESS);
    // Clientbound limit is 1 MiB, much larger than 4096 source indices.
    job.sequence+=1;
    response.data=counts.encode(job.sequence,&job.retired);
    job.retired.clear();
    s.retry=Some((job.player,response,MAX_RETRIES));
    flush(s,host);
}

fn cancel_job(s:&mut Session,host:&mut dyn ServerHost,p:PlayerRef,packet:&Packet){
    let lang=server_language(host);
    if s.partial.as_ref().is_some_and(|(part,_)|part.code==PLACE && part.matches(packet)){
        s.partial=None;
        s.retry=Some((p,packet.reply(OBSTACLE),MAX_RETRIES));
        flush(s,host);
        let _=p.tell(host,crate::line(lang.text("Transferencia cancelada.","Transfer cancelled.").into()));
        return;
    }
    if let Some(job)=s.job.as_mut().filter(|j|j.packet.matches(packet)) {
        if job.task.cancel(){
            job.cancelling=true;
            if s.retry.as_ref().is_some_and(|(_,packet,_)|packet.code==PROGRESS) {
                // The rejected batch never reached the wire. Its sequence can
                // be reused to announce rollback instead of delaying cancel.
                s.retry=None;
                job.sequence-=1;
            }
            advance(s,host);
            return;
        }
        let _=p.tell(host,crate::line(lang.text("La edición está finalizando. Espera el resultado y usa Ctrl+Z si se completa.",
            "The edit is finishing. Wait for the result and use Ctrl+Z if it succeeds.").into()));
        let _=notify(host,p,&packet.reply(CANCEL_DENIED));
    } else {
        if s.retry.is_some(){flush(s,host);}
        else {let _=notify(host,p,&packet.reply(OBSTACLE));}
    }
}
fn advance(s:&mut Session,host:&mut dyn ServerHost) {
    if !flush(s,host){return;}
    let Some(job)=s.job.as_mut() else{return};
    let p=job.player;
    let level=job.task.level;
    if validate(host,p,&job.packet.dimension)!=Ok(level) {
        if !job.paused {
            job.paused=true;
            send_progress(s,host);
            let lang=server_language(host);
            let _=p.tell(host,crate::line(lang.text("Edición en pausa. Regresa al mundo en creativo sin otros jugadores.",
                "Edit paused. Return to the world alone in creative.").into()));
        }
        return;
    }
    job.paused=false;
    let Some(player)=p.entity().bounding_box(host) else{return};
    let Some(border)=level.world_border(host) else{return};
    let Some((min_y,height))=level.height(host) else{return};
    let Some(max_y)=min_y.checked_add(height).filter(|&max|max>min_y) else{return};
    let air=["minecraft:air","minecraft:cave_air","minecraft:void_air"].map(|n|host.block_state_id(n));
    let mut w=Level{host,level,dimension:&job.packet.dimension,air,has_data:Default::default(),loaded:Default::default()};
    let pose=job.pose;
    let result=job.task.step_reporting(&mut s.history,&mut w,Bounds{player,border,height:[min_y,max_y]},BUDGET,|pos|{
        if !job.progress_failed && let Some(local)=pose.source_cell(pos){
            job.retired.push(crate::blueprint::index(pose.span,local) as u32);
        }
    });
    if matches!(result,Ok(None)){
        send_progress(s,host);
        return;
    }
    let Job{task,mut packet,incompatible,..}=s.job.take().unwrap();
    let lang=server_language(host);
    let show=matches!(task.op,Operation::Check|Operation::Place);
    let message=match result {
        Ok(Some(Outcome{count,skipped}))=>{
            let verb=match task.op {
                Operation::Place=>lang.text("Plano colocado · Ctrl+Z para deshacer","Plan placed · Ctrl+Z to undo"),
                Operation::Check=>lang.text("Zona comprobada","Area checked"),
                Operation::Undo=>lang.text("Deshecho · Ctrl+Y para rehacer","Undone · Ctrl+Y to redo"),
                Operation::Redo=>lang.text("Rehecho · Ctrl+Z para deshacer","Redone · Ctrl+Z to undo"),
            };
            packet.code=if task.op==Operation::Place {PLACED}else{READY};
            let verb=if task.op==Operation::Place && count==0 && task.actor_count==0 {lang.text("Nada que colocar","Nothing to place")}else{verb};
            let mut msg=if show {
                let unit=if task.op==Operation::Place {lang.text("colocados","placed")}else{lang.text("previstos","planned")};
                format!("{verb} · {count} {unit} · {skipped} {} · {} {}",lang.text("omitidos","skipped"),
                    task.rejected,lang.text("rechazados","rejected"))
            }else{
                format!("{verb} · {count} {} · {skipped} {}",lang.text("bloques","blocks"),lang.text("sin cambios","unchanged"))
            };
            if let Some(name)=incompatible {msg.push_str(&format!(" ({name})"));}
            if task.outside>0 {msg.push_str(&format!(" · {} {}",task.outside,lang.text("fuera de altura, omitidos","outside build height, skipped")));}
            if task.overlay {
                msg.push_str(&format!(" · {} · {} {} · {} {}",lang.text("Superponer","Overlay"),task.replaced,
                    lang.text("reemplazos","replaced"),task.protected,lang.text("protegidos","protected")));
            }
            if task.loaded+task.omitted>0 && task.op==Operation::Place {
                msg.push_str(&format!(" · {} · {} {} · {} {}",lang.text("Datos de bloques","Block data"),task.loaded,
                    lang.text("cargados","loaded"),task.omitted,lang.text("omitidos","skipped")));
            }
            if task.actor_count+task.actor_skipped>0 {
                msg.push_str(&format!(" · {} {} · {} {}",task.actor_count,lang.text("entidades","entities"),
                    task.actor_skipped,lang.text("omitidas","skipped")));
            }
            msg
        }
        Err(e)=>{
            packet.code=OBSTACLE;
            let pos=e.marker().map(|pos|{
                for v in pos {packet.data.extend(v.to_le_bytes());}
                format!(" {pos:?}")
            }).unwrap_or_default();
            format!("{}{pos}",lang.diagnostic(problem(e).into()))
        }
        Ok(None)=>return,
    };
    let _=p.tell(host,crate::line(message));
    if show {
        s.retry=Some((p,packet,MAX_RETRIES));
        flush(s,host);
    }
}
pub fn tick(host:&mut dyn ServerHost){
    let mut s={
        let mut slot=SESSION.lock().unwrap_or_else(|e|e.into_inner());
        if !slot.as_ref().is_some_and(|s|s.job.is_some() || s.retry.is_some()){return;}
        slot.take().unwrap()
    };
    advance(&mut s,host);
    *SESSION.lock().unwrap_or_else(|e|e.into_inner())=Some(s);
}
fn receive(packet:Packet,cx:&mut dyn IPayloadContext)->Result<(),String>{
    let Ok(p)=cx.player() else{return Ok(())};
    let Ok(host)=cx.server_host() else{return Ok(())};
    let level=match validate(host,p,&packet.dimension){
        Ok(level)=>level,Err(e)=>{
            // Losing creative privileges during a fragmented transfer must
            // release this player's buffered prefix without enabling edits.
            let aborted=if matches!(packet.code,FRAGMENT|CANCEL) {
                let mut storage=SESSION.lock().unwrap_or_else(|e|e.into_inner());
                if let Some(s)=storage.as_mut().filter(|s|s.owner==p.uuid())
                    && s.partial.as_ref().is_some_and(|(part,_)|part.matches(&packet)){
                    s.partial=None;
                    true
                }else{false}
            }else{false};
            if !aborted && packet.code==FRAGMENT && fragment_offset(&packet).is_some_and(|at|at>0) {
                return Ok(());
            }
            if aborted || matches!(packet.code,PLACE|FRAGMENT) {let _=notify(host,p,&packet.reply(OBSTACLE));}
            else if packet.code==CANCEL {let _=notify(host,p,&packet.reply(CANCEL_DENIED));}
            let msg=server_language(host).diagnostic(e.into());
            let _=p.tell(host,crate::line(msg));return Ok(());
        }
    };
    if packet.code==HANGING {capture_hanging(host,level,p,packet);return Ok(());}
    let owner=p.uuid();
    let mut s=SESSION.lock().unwrap_or_else(|e|e.into_inner()).take()
        .filter(|s|s.owner==owner).unwrap_or_else(||Session::new(owner));
    let failure=matches!(packet.code,PLACE|FRAGMENT).then(||packet.reply(OBSTACLE));
    if packet.code==CANCEL {
        cancel_job(&mut s,host,p,&packet);
    } else if s.admit(&packet) && let Err(e)=start(&mut s,host,p,packet){
        if let Some(reply)=failure {
            if s.retry.is_none() {
                s.retry=Some((p,reply,MAX_RETRIES));
                flush(&mut s,host);
            }else{let _=notify(host,p,&reply);}
        }
        let msg=server_language(host).diagnostic(e);
        let _=p.tell(host,crate::line(msg));
    }
    *SESSION.lock().unwrap_or_else(|e|e.into_inner())=Some(s);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{progress::{Build,Counts,Stage},scene::{Mode,Scene}};

    struct Blocks {span:Pos,cells:Vec<u8>}
    impl World<u8> for Blocks {
        fn read(&self,p:Pos)->Option<u8>{self.cells.get(crate::blueprint::index(self.span,p)).copied()}
        fn air(&self,id:u8)->bool{id==0}
        fn set(&mut self,p:Pos,id:u8)->bool {
            self.cells[crate::blueprint::index(self.span,p)]=id;
            true
        }
    }
    fn placing(span:Pos)->(State,Packet){
        let n=crate::blueprint::volume(span).unwrap();
        let clip=Arc::new(Blueprint::new(span,vec!["minecraft:stone".into()],vec![1;n]).unwrap());
        let pose=Pose::new([0;3],0,false).unwrap().with_span(span);
        let state=State{clip:Some(clip),scene:Some(Scene::from_pose(pose)),mode:Some(Mode::All),
            build:Some(Build::new(n,n,Language::Spanish).unwrap()),serial:10,..Default::default()};
        (state,Packet{code:PLACE,serial:10,dimension:"minecraft:overworld".into(),
            x:0,y:0,z:0,turn:0,mirrored:false,overlay:false,data:vec![]})
    }
    fn deliver(state:&mut State,packet:&Packet){
        let wire=mod_api::encode_payload(packet,1024*1024).unwrap();
        apply_reply(state,&mod_api::decode_payload::<Packet>(&wire).unwrap());
    }
    #[test]
    fn structure_fix_one_request_per_serial_including_late_fragments(){
        let mut s=Session::new(1);
        let mut p=Packet{code:PLACE,serial:13,dimension:"minecraft:overworld".into(),
            x:0,y:0,z:0,turn:0,mirrored:false,overlay:false,data:vec![1;CHUNK+2]};
        let first=fragment(&p,0);
        assert!(s.admit(&first));
        assert!(assemble(&mut s.partial,first).unwrap().is_none());
        assert!(!s.admit(&fragment(&p,0)));
        let last=fragment(&p,CHUNK);
        assert!(s.admit(&last));
        assert_eq!(assemble(&mut s.partial,last).unwrap().unwrap().data,p.data);
        assert!(!s.admit(&fragment(&p,CHUNK)));
        assert!(!s.admit(&p));
        p.serial+=1;
        assert!(s.admit(&p));
        assert!(!s.admit(&p));
        p.serial-=1;
        assert!(!s.admit(&p));
    }

    #[test]
    fn structure_fix_busy_channel_and_missing_confirmation_are_bounded(){
        use mod_api::PayloadSendError;
        let mut budget=MAX_RETRIES;
        for _ in 0..MAX_RETRIES {
            budget=retry_budget(&PayloadSendError::Backpressure,budget).unwrap();
        }
        assert!(retry_budget(&PayloadSendError::Backpressure,budget).is_none());
        assert!(retry_budget(&PayloadSendError::StaleToken(PayloadId("finterlab:arch".into())),MAX_RETRIES).is_none());
        let (mut state,req)=placing([1;3]);
        let wait=|state:&mut State,n|for _ in 0..n {assert!(!state.build.as_mut().unwrap().expired())};
        wait(&mut state,599);
        let mut reply=req.reply(PROGRESS);
        reply.data=Counts{stage:Stage::Paused,done:0,total:1}.encode(1,&[]);
        deliver(&mut state,&reply);
        wait(&mut state,650);
        reply.data=Counts{stage:Stage::Write,done:0,total:1}.encode(2,&[]);
        deliver(&mut state,&reply);
        wait(&mut state,599);
        deliver(&mut state,&reply); // duplicates cannot extend the deadline
        assert!(state.build.as_mut().unwrap().expired());
        state.clear();
        deliver(&mut state,&req.reply(PLACED));
        assert!(state.build.is_none() && state.scene.is_none() && state.clip.is_some());
    }

    #[test]
    fn structure_fix_mixed_universal_plan_tracks_only_confirmed_writes(){
        use crate::placement::Result as EditResult;
        struct WorldWithRefusal { map:Blocks, refuse:Pos, attempts:usize }
        impl World<u8> for WorldWithRefusal {
            fn read(&self,p:Pos)->Option<u8>{self.map.read(p)}
            fn air(&self,id:u8)->bool{id==0}
            fn set(&mut self,p:Pos,s:u8)->bool{self.map.set(p,s)}
            fn place(&mut self,p:Pos,s:u8)->Write {
                if p==self.refuse {self.attempts+=1;return Write::Refused;}
                self.map.place(p,s)
            }
        }
        let clip=crate::format::decode(include_bytes!("../../ci/plan/FinterLab-Test.schem"),false).unwrap();
        let pose=Pose::new([0;3],0,false).unwrap().with_span(clip.span);
        // Simulate a server missing the stone entry, then a separate runtime
        // refusal. No changes to the plan or its source indices.
        let states:Vec<_>=clip.palette.iter().map(|s|(s!="minecraft:stone").then_some((1u8,false))).collect();
        let mut cells=vec![];
        let excluded=compatible_cells(&clip,pose,&states,&mut cells).unwrap();
        assert_eq!((cells.len(),excluded.rejected),(15,1));
        assert_eq!(excluded.example.as_deref(),Some("minecraft:stone"));
        let missing=clip.cells(pose).find(|&(_,i)|states[i].is_none()).unwrap().0;
        let (same,refuse,edited)=(cells[0].0,cells[2].0,cells[4].0);
        let mut w=WorldWithRefusal{map:Blocks{span:clip.span,cells:vec![0;clip.data.len()]},refuse,attempts:0};
        w.set(same,1);
        w.set(missing,7);
        let mut h:History<u8,u8>=History::default();
        let mut task=Task::new(&h,Operation::Place,0,cells,vec![]).unwrap();
        task.rejected=excluded.rejected;
        let bounds=Bounds{player:[[-2.;3],[-1.;3]],border:[-64.,-64.,64.,64.],height:[0,300]};
        let run=|t:&mut Task<u8,u8,()>,h:&mut History<u8,u8>,w:&mut WorldWithRefusal|->EditResult<Outcome>{
            for _ in 0..40 {
                if let Some(result)=t.step(h,w,bounds,5)? {return Ok(result);}
                let (_,done,total)=t.progress();
                assert!(done<=total);
            }
            panic!("edit never finished")
        };
        let result=run(&mut task,&mut h,&mut w).unwrap();
        assert_eq!((result.count,result.skipped,task.rejected,w.attempts),(13,1,2,1));
        w.set(edited,4);
        for (op,value) in [(Operation::Undo,0),(Operation::Redo,1)] {
            let mut t=Task::new(&h,op,0,vec![],vec![]).unwrap();
            assert_eq!(run(&mut t,&mut h,&mut w).unwrap().count,12);
            for (pos,_) in clip.cells(pose) {
                let expected=if pos==edited {4}else if pos==same {1}else if pos==refuse {0}
                    else if pos==missing {7}else{value};
                assert_eq!(w.read(pos),Some(expected));
            }
        }
        assert_eq!(w.attempts,1);
        // The rejected cell must never be revisited by cancellation, even
        // when another player edit there matches the intended block.
        let mut h:History<u8,u8>=History::default();
        let mut task=Task::new(&h,Operation::Place,0,
            vec![(refuse,1),(edited,1),(same,2)],vec![]).unwrap();
        task.overlay=true;
        assert_eq!(task.step(&mut h,&mut w,bounds,11),Ok(None));
        assert_eq!((task.rejected,task.progress()),(1,(crate::placement::Phase::Write,1,2)));
        w.set(refuse,1);
        assert!(task.cancel());
        assert_eq!(run(&mut task,&mut h,&mut w),Err(Failure::Cancelled));
        assert_eq!((w.read(refuse),w.read(edited),w.read(same)),(Some(1),Some(4),Some(1)));
        assert!(matches!(Task::new(&h,Operation::Undo,0,vec![],vec![]),Err(Failure::NoHistory)));
    }
    #[test]
    fn creative_steps_through_typed_progress_to_completion_or_cancellation(){
        const BOUNDS:Bounds=Bounds{player:[[-2.;3],[-1.;3]],border:[-64.,-64.,200.,200.],height:[0,300]};
        for (span,cancel) in [([23,1,1],false),([24;3],false),([100,30,100],false),([24;3],true)]{
            let (mut state,request)=placing(span);
            let pose=state.scene.unwrap().pose().unwrap();
            let weak=Arc::downgrade(&state.build.as_ref().unwrap().hidden);
            let clip=state.active().unwrap().clone();
            let n=clip.count;
            let mut world=Blocks{span,cells:vec![0;n]};
            let mut history=History::<u8,u8>::default();
            let blocks=clip.cells(pose).map(|(p,_)|(p,1)).collect();
            let mut task=Task::new(&history,Operation::Place,0,blocks,vec![]).unwrap();
            let mut confirmed=0;
            let mut cancelling=false;
            let mut sequence=0;
            let mut indices=vec![];
            let mut saw_rollback=false;
            loop {
                indices.clear();
                let result=task.step_reporting(&mut history,&mut world,BOUNDS,BUDGET,|p|{
                    indices.push(crate::blueprint::index(span,pose.source_cell(p).unwrap()) as u32);
                });
                for &i in &indices {
                    assert_eq!(i as usize,confirmed);
                    assert_eq!(world.cells[confirmed],1);
                    confirmed+=1;
                }
                if result!=Ok(None) {
                    if cancel {
                        assert!(saw_rollback);
                        assert_eq!(result,Err(Failure::Cancelled));
                        assert!(world.cells.iter().all(|&v|v==0));
                        deliver(&mut state,&request.reply(OBSTACLE));
                        assert_eq!(state.scene.unwrap().pose(),Some(pose));
                    }else{
                        assert_eq!(result,Ok(Some(Outcome{count:n,skipped:0})));
                        assert_eq!(confirmed,n);
                        assert!(world.cells.iter().all(|&v|v==1));
                        deliver(&mut state,&request.reply(PLACED));
                        assert!(state.mode.is_none() && state.scene.is_none());
                    }
                    assert!(state.build.is_none() && weak.upgrade().is_none());
                    break;
                }
                sequence+=1;
                let mut update=request.reply(PROGRESS);
                let counts=Counts::server(task.progress(),false,cancelling);
                update.data=counts.encode(sequence,&indices);
                deliver(&mut state,&update);
                let build=state.build.as_ref().unwrap();
                assert_eq!(build.counts,counts);
                assert_eq!(build.changed.len(),indices.len());
                assert_eq!(build.hidden.iter().map(|w|w.count_ones() as usize).sum::<usize>(),confirmed);
                match counts.stage {
                    Stage::Scan=>assert!(confirmed==0 && build.label.contains("revisados")),
                    Stage::Write=>{
                        assert_eq!(counts.done,confirmed);
                        assert_eq!(counts.total,n);
                        assert!(build.label.contains(&format!("{}% · {confirmed}/{n}",confirmed*100/n)));
                        if cancel && confirmed>2048 {assert!(task.cancel());cancelling=true;}
                    }
                    Stage::Cancelling=>{
                        saw_rollback=true;
                        assert_eq!(counts.done,world.cells.iter().filter(|&&v|v==1).count());
                    }
                    _=>panic!("unexpected phase: {counts:?}"),
                }
            }
        }
    }
    #[test]
    fn pause_and_rollback_keep_hud_counts_separate_and_release_on_unload(){
        use crate::placement::Phase;
        let (mut state,req)=placing([24;3]);
        let size=Arc::downgrade(&state.build.as_ref().unwrap().hidden);
        let clip=Arc::downgrade(state.clip.as_ref().unwrap());
        let previous=state.rendering;
        let mut update=req.reply(PROGRESS);
        for (step,(phase,paused,word)) in [
            (Phase::Scan,true,"En pausa"),
            (Phase::Write,false,"Colocando"),
            (Phase::Rollback,false,"Error"),
        ].into_iter().enumerate(){
            update.data=Counts::server((phase,12,13824),paused,false).encode(step as u32+1,&[]);
            deliver(&mut state,&update);
            let build=state.build.as_ref().unwrap();
            assert!(build.label.contains(word));
            assert_eq!(build.counts.done,if paused {0}else{12});
            assert_eq!(state.rendering,previous);
        }
        state.leave_world();
        assert!(state.build.is_none() && size.upgrade().is_none() && clip.upgrade().is_none());
    }

    #[test]
    fn stale_and_malformed_updates_do_not_hide_cells_or_clear_a_new_preview(){
        let (mut state,req)=placing([16;3]);
        let mut p=req.reply(PROGRESS);
        let counts=Counts{stage:Stage::Scan,done:4096,total:4096};
        p.data=counts.encode(1,&[0,4096]);
        deliver(&mut state,&p);
        p.data=counts.encode(2,&[0]);
        deliver(&mut state,&p);
        p.data=counts.encode(1,&[0,1]);
        p.serial-=1;
        deliver(&mut state,&p);
        p.serial+=1;
        p.x+=1;
        deliver(&mut state,&p);
        assert!(state.build.as_ref().unwrap().hidden.iter().all(|&w|w==0));
        p.x=0;
        p.data=counts.encode(1,&(0..4096).collect::<Vec<_>>());
        deliver(&mut state,&p);
        assert!(state.build.as_ref().unwrap().hidden.iter().all(|&w|w==u64::MAX));
        state.set_survival(true);
        assert!(state.prepare(Operation::Place).is_err());
        assert!(!state.mouse(crate::MIDDLE,true,true));
        state.set_survival(false);
        let mut error=req.reply(OBSTACLE);
        error.data=[4i32,10,12].into_iter().flat_map(i32::to_le_bytes).collect();
        deliver(&mut state,&error);
        deliver(&mut state,&req.reply(PLACED));
        assert_eq!(state.blocked,Some([4,10,12]));
        assert!(state.build.is_none() && state.scene.is_some());
    }

    #[test]
    fn creative_errors_have_english_feedback(){
        for failure in [Failure::Unavailable([0;3]),Failure::Contents([0;3]),Failure::Obstacle([0;3]),
            Failure::Overlap([0;3]),Failure::Distance([0;3]),Failure::Reverted([0;3]),Failure::Incomplete([0;3]),
            Failure::NoHistory,Failure::WrongLevel,Failure::Memory,Failure::Cancelled] {
            let message=problem(failure);
            assert_ne!(Language::English.diagnostic(message.into()),message);
        }
    }
    #[test]
    fn server_hanging_capture_only_transfers_relative_simple_data(){
        use mod_api::Tag;
        let mut data=Compound::new();
        data.insert("block_pos".into(),Tag::IntArray(vec![-21,-5,30]));
        data.insert("facing".into(),Tag::Byte(2));
        data.insert("variant".into(),Tag::String("minecraft:kebab".into()));
        let min=[-22,-6,28];
        let painting=hanging_detail("minecraft:painting",&data,min).unwrap();
        assert_eq!(painting,crate::blueprint::Decoration::Painting{anchor:[1,1,2],facing:2,variant:"minecraft:kebab".into()});
        data.insert("Facing".into(),Tag::Byte(3));
        data.insert("ItemRotation".into(),Tag::Byte(7));
        let mut item=Compound::new();
        item.insert("id".into(),Tag::String("minecraft:stone".into()));
        data.insert("Item".into(),Tag::Compound(item.clone()));
        let frame=hanging_detail("minecraft:glow_item_frame",&data,min).unwrap();
        assert_eq!(frame,crate::blueprint::Decoration::Frame{anchor:[1,1,2],facing:3,rotation:7,item:Some("minecraft:stone".into())});
        data.insert("ItemRotation".into(),Tag::Byte(-1));
        assert!(hanging_detail("minecraft:item_frame",&data,min).is_none());
        data.remove(&"ItemRotation".into());
        item.insert("components".into(),Tag::Int(1));
        data.insert("Item".into(),Tag::Compound(item));
        assert!(hanging_detail("minecraft:item_frame",&data,min).is_none());
        assert!(hanging_detail("minecraft:painting",&data,[0,0,i32::MIN]).is_none());
    }
    #[test]
    fn edits_are_singleplayer_creative_only() {
        for owner in [false,true] {for creative in [false,true] {for n in 0..=2 {
            assert_eq!(permitted(owner,creative,n),(owner,creative,n)==(true,true,1));
        }}}
    }
    #[test]
    fn response_codes_and_invalid_pose_are_not_world_requests() {
        let mut p=Packet{code:PLACED,serial:5,dimension:"minecraft:overworld".into(),
                         x:-2,y:-60,z:7,turn:3,mirrored:true,overlay:false,data:vec![]};
        for code in [-1,0,PLACED,READY,PROGRESS,CANCEL,CANCEL_DENIED,OBSTACLE,OBSTACLE+14,i32::MAX] {p.code=code;assert_eq!(p.op(),None);}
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
                         x:25,y:-60,z:-7,turn,mirrored,overlay:mirrored,data:vec![]};
            let wire=mod_api::encode_payload(&p,128).unwrap();
            let result=mod_api::decode_payload::<Packet>(&wire).unwrap();
            assert_eq!(result.op(),Some(Operation::Place));
            assert_eq!(result.serial,p.serial);
            assert_eq!(result.overlay,p.overlay);
            assert_eq!(result.dimension,p.dimension);
            assert_eq!(result.pose().unwrap().cells(),p.pose().unwrap().cells());
            assert_eq!(result.pose().unwrap().names(),p.pose().unwrap().names());
            let pose=result.pose().unwrap().with_span([4,3,9]);
            for i in 0..108 {
                let cell=crate::blueprint::local(pose.span,i);
                assert_eq!(pose.source_cell(pose.remap(cell)),Some(cell));
            }
            assert_eq!(pose.source_cell([i32::MIN,0,0]),None);
        }}
    }

    #[test]
    fn clipboard_payload_rebuilds_identical_obstacle_indices() {
        let c=Blueprint::new([3,1,2],vec!["minecraft:stone".into()],vec![0,1,1,0,0,1]).unwrap();
        for turn in 0..24 {
            let p=Packet{code:CHECK,serial:4,dimension:"minecraft:overworld".into(),
                         x:-9,y:64,z:3,turn,mirrored:true,overlay:false,data:c.pack()};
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
                     x:-9,y:64,z:3,turn:1,mirrored:true,overlay:false,data:c.pack()};
        let wire=mod_api::encode_payload(&p,16384).unwrap();
        let received=mod_api::decode_payload::<Packet>(&wire).unwrap();
        assert_eq!(Blueprint::unpack(&received.data).unwrap(),c);
        assert_eq!(c.cells(received.pose().unwrap()).count(),1024);
    }

    #[test]
    fn actor_rotation_uses_raw_nbt_float_bits() {
        let a=Actor{kind:"minecraft:armor_stand".into(),pos:[0.;3],rot:[-12.5,1.25],flags:2,dye:None,pose:None,detail:None};
        let nbt=spawn_data(&a);
        let Some(mod_api::Tag::List(angles))=nbt.values().find(|v|matches!(v,mod_api::Tag::List(_))) else {panic!()};
        assert_eq!(angles.len(),2);
        for (angle,v) in angles.iter().zip(a.rot){
            assert!(matches!(angle,mod_api::Tag::Float(bits) if *bits==v.to_bits()));
        }
    }
    #[test]
    fn fragmented_build_rejects_missing_or_mixed_parts() {
        let c=Blueprint::new([100,20,10],vec!["minecraft:stone".into()],vec![1;20000]).unwrap();
        let mut p=Packet{code:PLACE,serial:5,dimension:"minecraft:overworld".into(),x:0,y:0,z:0,turn:0,mirrored:false,overlay:false,data:c.pack()};
        let mut pending=None;
        let mut oversized=fragment(&p,0);
        oversized.data[5..9].copy_from_slice(&((MAX_PLAN+1) as u32).to_le_bytes());
        assert!(assemble(&mut pending,oversized).is_err());
        assert!(assemble(&mut pending,fragment(&p,0)).unwrap().is_none());
        let mut short=fragment(&p,CHUNK);
        short.data.truncate(9);
        assert!(assemble(&mut pending,short).is_err());
        assert!(pending.is_none());
        assert!(assemble(&mut pending,fragment(&p,CHUNK)).is_err());
        assert!(assemble(&mut pending,fragment(&p,0)).unwrap().is_none());
        let mut wrong=fragment(&p,CHUNK);
        wrong.data[5..9].copy_from_slice(&(24000u32).to_le_bytes());
        assert!(assemble(&mut pending,wrong).is_err());
        assert!(assemble(&mut pending,fragment(&p,0)).unwrap().is_none());
        p.serial+=1;
        assert!(assemble(&mut pending,fragment(&p,CHUNK)).is_err());
        let mut packets=0;
        for at in (0..p.data.len()).step_by(CHUNK) {
            let part=fragment(&p,at);
            let encoded=mod_api::encode_payload(&part,16384).unwrap();
            let wire=mod_api::decode_payload::<Packet>(&encoded).unwrap();
            if let Some(full)=assemble(&mut pending,wire).unwrap() {
                packets+=1;
                assert_eq!(at/CHUNK,3);
                assert_eq!(Blueprint::unpack(&full.data).unwrap(),c);
            }
        }
        assert_eq!(packets,1);
    }

    #[test]
    fn server_filters_unknown_items_oversized_stacks_and_missing_loot() {
        use crate::blueprint::Stack;
        let c=Cargo::Items(vec![
            Stack{slot:3,id:"minecraft:stick".into(),count:13},
            Stack{slot:5,id:"minecraft:absent".into(),count:3},
            Stack{slot:4,id:"minecraft:stick".into(),count:65}]);
        let (data,skipped)=cargo_data(&c,|id|(id=="minecraft:stick").then_some(64),|_|false);
        assert_eq!(skipped,2);
        assert!(matches!(data.get(&"Items".into()),Some(mod_api::Tag::List(v)) if v.len()==1));
        let loot=Cargo::Loot("minecraft:chests/simple_dungeon".into(),-22);
        assert_eq!(cargo_data(&loot,|_|None,|_|false),(Compound::new(),1));
        let (data,skipped)=cargo_data(&loot,|_|None,|_|true);
        assert_eq!(skipped,0);
        assert_eq!(data.get(&"LootTableSeed".into()),Some(&mod_api::Tag::Long(-22)));
    }

    #[test]
    fn typed_machine_and_sign_metadata() {
        let (data,loss)=cargo_data(&Cargo::Crafter{disabled:511,items:vec![]},|_|None,|_|false);
        assert_eq!(loss,0);
        assert_eq!(data.get(&"disabled_slots".into()),Some(&mod_api::Tag::IntArray((0..9).collect())));
        let (data,loss)=cargo_data(&Cargo::Comparator(9),|_|None,|_|false);
        assert_eq!(loss,0);
        assert_eq!(data.get(&"OutputSignal".into()),Some(&mod_api::Tag::Int(9)));
        let side=crate::blueprint::SignSide::default();
        let (data,loss)=cargo_data(&Cargo::Sign{front:side.clone(),back:side,waxed:true},|_|None,|_|false);
        assert_eq!(loss,0);
        assert_eq!(data.get(&"is_waxed".into()),Some(&mod_api::Tag::Byte(1)));
    }
}
