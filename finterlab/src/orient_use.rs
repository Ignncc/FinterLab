//! An orientation request is inert until the owner's next matching UseItemOn.
//! Only the engine places and consumes. Its preview and real use may ask the
//! same Part twice, so the answer must be repeatable within that one click.
use crate::{orientation::Rule, scene::Pos, smart::{FACES,Hit}, survival::prop};
use mod_api::{BlockPart, BlockState, ClientHost, Direction, EntityPlaceEvent, Flow, GameMode,
    Hand, HostBlockStates, HostSide, IPayloadContext, InteractionResult, ItemKey, LevelDimension,
    LevelHost, PayloadCodec, PayloadId, PlacementSource, PlayerRef, Registrar, RightClickBlockEvent,
    ServerHost, StateForPlacementEvent, ToClient, ToServer};
use std::sync::{Arc,Mutex};

#[derive(PayloadCodec)]
struct Wish {
    ticket:i64,
    dimension:String, x:i32, y:i32, z:i32, face:i32, expected:String,
}
impl Wish {
    fn hit(&self)->Option<Hit>{
        let face=u8::try_from(self.face).ok()?;
        let delta=FACES.get(face as usize)?;
        let support=[self.x,self.y,self.z];
        let mut at=support;
        for i in 0..3 {at[i]=at[i].checked_add(delta[i])?;}
        Some(Hit{support,face,at})
    }
}

static UP:Mutex<Option<ToServer<Wish>>>=Mutex::new(None);
static DOWN:Mutex<Option<ToClient<Wish>>>=Mutex::new(None);
pub fn request(host:&mut dyn ClientHost,hit:Hit,name:&str,ticket:i64)->bool {
    let Some(dimension)=crate::bridge::dimension(host) else{return false};
    if dimension.len()>256 || name.len()>512 || !Rule::read(name).automatic() {return false;}
    let [x,y,z]=hit.support;
    let wish=Wish{ticket,dimension,x,y,z,face:hit.face.into(),expected:name.into()};
    let tx=UP.lock().unwrap_or_else(|e|e.into_inner()).clone();
    tx.is_some_and(|tx|tx.send(host,&wish).is_ok())
}

#[derive(Clone)]
struct Active {
    owner:PlayerRef, dimension:LevelDimension, hit:Hit, item:ItemKey,
    block:mod_api::BlockKey, expected:String,
}
#[derive(Default)]
struct Session {
    next:Option<(PlayerRef,Wish,u8)>,
    active:Option<Active>,
}
static SESSION:Mutex<Session>=Mutex::new(Session{next:None,active:None});
fn session()->std::sync::MutexGuard<'static,Session>{
    SESSION.lock().unwrap_or_else(|e|e.into_inner())
}
pub fn clear(){*session()=Session::default();}
pub fn tick(){
    let mut s=session();
    s.active=None;
    if let Some((_,_,ttl))=&mut s.next {
        *ttl-=1;
        if *ttl==0 {s.next=None;}
    }
}

pub fn register(r:&mut dyn Registrar,state:Arc<Mutex<crate::State>>){
    let (up,down)=r.payload_handlers().registrar("1").optional().play_bidirectional_typed(
        PayloadId("finterlab:orientation".into()),|q:Wish,cx:&mut dyn IPayloadContext|{
            let Ok(p)=cx.player() else{return Ok(())};
            let Ok(host)=cx.server_host() else{return Ok(())};
            if !p.is_singleplayer_owner(host){return Ok(());}
            // Payloads can be staged until commit. The client must wait for
            // this acknowledgement before sending the ordinary use packet.
            clear();
            if q.expected.len()<=512 && q.dimension.len()<=256 && q.hit().is_some()
                && Rule::read(&q.expected).automatic() && p.game_mode(host)==Some(GameMode::Survival)
                && p.dimension(host).is_some_and(|id|id.to_string()==q.dimension)
                && host.players().server_players().len()==1 {
                let tx=DOWN.lock().unwrap_or_else(|e|e.into_inner()).clone();
                if tx.is_some_and(|tx|tx.send(host,p,&q).is_ok()){session().next=Some((p,q,80));}
            }
            Ok(())
        },move |q:Wish,cx:&mut dyn IPayloadContext|{
            let Ok(host)=cx.client_host() else{return Ok(())};
            if let Some(hit)=q.hit() && crate::bridge::dimension(host).as_deref()==Some(&q.dimension) {
                state.lock().unwrap_or_else(|e|e.into_inner()).smart.oriented(q.ticket,hit,&q.expected);
            }
            Ok(())
        });
    *UP.lock().unwrap_or_else(|e|e.into_inner())=Some(up);
    *DOWN.lock().unwrap_or_else(|e|e.into_inner())=Some(down);
    for class in ["rotated_pillar","abstract_furnace","glazed_terracotta","carved_pumpkin",
        "loom","stonecutter","chiseled_book_shelf","barrel","dispenser","piston_base",
        "observer","slab","stair","trap_door","lectern","chest"] {
        r.block_part_tag(&format!("horizon:class/{class}"),Orient);
    }
}

fn center(pos:Pos)->[f64;3]{pos.map(|x|f64::from(x)+0.5)}

// Only bind a centred main-hand use on the same real support. Ordinary
// crosshair clicks, including a manual fallback, retain their exact hit.
pub fn click(side:HostSide<'_>,event:&mut RightClickBlockEvent<'_>)->Flow {
    let HostSide::Server(host)=side else{return Flow::Continue};
    let pending={
        let mut s=session();
        s.active=None;
        s.next.take()
    };
    let Some((p,q,_))=pending else{return Flow::Continue};
    let Some(hit)=q.hit() else{return Flow::Continue};
    let c=event.click;
    if c.player!=p.uuid() || c.dimension.key().id()!=q.dimension || c.hand!=Hand::Main
        || c.pos!=hit.support || c.hit.face!=FACES[hit.face as usize] ||
        c.hit.inside || c.hit.point!=center(c.pos) {return Flow::Continue;}
    let validate=||{
        if !p.is_singleplayer_owner(host) || p.game_mode(host)!=Some(GameMode::Survival)
            || host.players().server_players().len()!=1 || p.dimension(host)?.to_string()!=q.dimension {
            return None;
        }
        let stack=c.stack?;
        let item=stack.item();
        let block=host.block_state_id(&q.expected)?.block();
        if stack.count()==0 || crate::inventory::protected(stack) || host.item_block(item)!=Some(block)
            || host.block_item(block)!=Some(item) {return None;}
        let level=p.level(host)?;
        let support=level.block_state(host,hit.support)?;
        if host.block_states().replaceable(support)? || host.block_states().has_block_entity(support)?
            || (matches!(Rule::read(&q.expected),Rule::Slab(_)) && support.block()==block)
            || !host.block_states().is_air(level.block_state(host,hit.at)?)? {return None;}
        Some(Active{owner:p,dimension:c.dimension,hit,item,block,expected:q.expected})
    };
    if let Some(active)=validate(){
        session().active=Some(active);
        Flow::Continue
    }else{
        *event.cancellation_result=InteractionResult::Fail;
        Flow::Cancel
    }
}

fn coords(p:mod_api::BlockPos)->Pos {[p.x,p.y,p.z]}
const DIRECTIONS:[Direction;6]=[Direction::Down,Direction::Up,Direction::North,Direction::South,Direction::West,Direction::East];

// Reject an unexpected engine preview (e.g. a prior Part took precedence).
// No listener may turn a rejected action back into an accepted one.
pub fn preview(host:&mut dyn ServerHost,event:&mut EntityPlaceEvent)->Flow {
    let active=session().active.clone();
    let Some(a)=active else{return Flow::Continue};
    if event.placer!=Some(a.owner.into()) {return Flow::Continue;}
    if coords(event.pos)==a.hit.at && event.state.block()==a.block &&
        host.block_state_string(event.state).is_some_and(|s|Rule::read(&s)==Rule::read(&a.expected)) {
        Flow::Continue
    }else{Flow::Cancel}
}

struct Orient;
#[mod_api::horizon_part]
impl BlockPart for Orient {
    fn state_for_placement(&self,level:&dyn LevelHost,event:&mut StateForPlacementEvent<'_>)
        ->Option<Option<BlockState>> {
        let a=session().active.clone()?;
        let ctx=event.context;
        if event.dimension!=a.dimension || event.state.block()!=a.block || ctx.item!=Some(a.item)
            || !matches!(ctx.source,PlacementSource::Player{..}) || ctx.inside
            || coords(ctx.hit_pos)!=a.hit.support || ctx.face!=DIRECTIONS[a.hit.face as usize]
            || ctx.hit!=center(a.hit.support) {return None;}
        if ctx.replace_clicked || coords(ctx.pos)!=a.hit.at || !event.fluid.is_empty(){return Some(None);}
        Some(candidate(level,event.state,a.hit.at,&a.expected))
    }
}

fn orient<T>(mut state:T,expected:&str,mut set:impl FnMut(T,&str,&str)->Option<T>)->Option<T>{
    let rule=Rule::read(expected);
    if !rule.automatic(){return None;}
    for key in rule.keys() {
        state=set(state,key,prop(expected,key)?)?;
    }
    Some(state)
}

fn candidate(level:&dyn LevelHost,state:BlockState,at:Pos,expected:&str)->Option<BlockState>{
    let mut state=orient(state,expected,|s,k,v|level.state_with_property(s,k,v))?;
    match Rule::read(expected) {
        Rule::Chest(facing)=>{
            // The Part runs before vanilla selects a partner. Never manufacture
            // either half, nor force a single where a connection is possible.
            if level.state_property(state,"type")? != "single" || !single_clear(at,facing,|pos|{
                if !level.is_loaded(pos){return None;}
                level.state_string(level.block_state(pos)?)
            }) {return None;}
        }
        Rule::Trapdoor(..) if level.try_has_neighbor_signal(at)?=>{
            state=level.state_with_property(state,"powered","true")?;
            state=level.state_with_property(state,"open","true")?;
        }
        Rule::Stair(top,d)=>{
            // Initial corner depends on existing stairs, not the saved shape.
            // Subsequent neighbour updates remain entirely in Horizon.
            let shape=corner(d,|side|{
                let mut pos=at;
                for (x,delta) in pos.iter_mut().zip(FACES[side as usize]) {*x=x.checked_add(delta)?;}
                let neighbor=level.block_state(pos)?;
                if !level.block_in_tag(neighbor.block(),"horizon:class/stair")? {return Some(None);}
                let name=level.state_string(neighbor)?;
                Some(match Rule::read(&name) {
                    Rule::Stair(t,f) if t==top=>Some(f),
                    _=>None,
                })
            })?;
            state=level.state_with_property(state,"shape",shape)?;
        }
        _=>{}
    }
    Some(state)
}

// The clockwise neighbour would be the right half; the counter-clockwise
// neighbour would be the left. A half pointing away already has its partner.
// A chest cannot be the clicked support (block entity), including on sneak.
pub(crate) fn single_clear(at:Pos,facing:u8,mut read:impl FnMut(Pos)->Option<String>)->bool {
    let clockwise=match facing {2=>5,3=>4,4=>2,5=>3,_=>return false};
    for (side,away) in [(clockwise,"left"),(clockwise^1,"right")] {
        let mut pos=at;
        for (x,delta) in pos.iter_mut().zip(FACES[side]) {
            let Some(next)=x.checked_add(delta) else{return false};
            *x=next;
        }
        let Some(name)=read(pos) else{return false};
        if name.split('[').next()!=Some("minecraft:chest"){continue;}
        let Some(dir)=prop(&name,"facing") else{return false};
        if dir==crate::orientation::NAMES[facing as usize]
            && prop(&name,"type")!=Some(away) {return false;}
    }
    true
}

fn corner(d:u8,mut neighbor:impl FnMut(u8)->Option<Option<u8>>)->Option<&'static str>{
    let left=match d {2=>4,3=>5,4=>3,5=>2,_=>return None};
    for (side,outer) in [(d,true),(d^1,false)] {
        if let Some(f)=neighbor(side)? && f/2!=d/2 && neighbor(f^u8::from(outer))?!=Some(d) {
            return Some(match (outer,f==left) {
                (true,true)=>"outer_left",(true,false)=>"outer_right",
                (false,true)=>"inner_left",(false,false)=>"inner_right",
            });
        }
    }
    Some("straight")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_blocks_facing_and_live_connections() {
        let [chest,lectern]=crate::special::universal();
        for name in [&chest,&lectern] {
            let keys=orient(Vec::new(),name,|mut out,k,v|{
                out.push(format!("{k}={v}"));
                Some(out)
            }).unwrap();
            assert_eq!(keys,["facing=south"]);
        }
        for (dir,right) in [("south",4),("north",5),("east",3),("west",2)] {
            let name=chest.replace("south",dir);
            let Rule::Chest(facing)=Rule::read(&name) else{panic!("single")};
            assert!(!single_clear([0;3],facing,|_|None));
            for side in [right,right^1] {
                let clear=|other:&str|single_clear([0;3],facing,|pos|
                    Some(if pos==FACES[side]{other.into()}else{"minecraft:air".into()}));
                assert!(!clear(&name));
                assert!(clear(&name.replace("chest","trapped_chest")));
                assert!(clear(&name.replace(dir,if dir=="north"{"south"}else{"north"})));
                for half in ["left","right"] {
                    let double=name.replace("single",half);
                    assert_eq!(clear(&double),(side==right)==(half=="left"));
                    assert!(!Rule::read(&double).automatic());
                    // A mismatched join remains an error but consumes no second chest.
                    let mark=crate::survival::compare(&name,&double);
                    assert_eq!(mark,crate::survival::Mark::Reconnect);
                    assert!(mark.conflict());
                }
            }
        }
    }

    #[test]
    fn wire_preserves_target_but_never_accepts_an_arbitrary_destination(){
        let q=Wish{ticket:72,dimension:"minecraft:overworld".into(),x:-2,y:64,z:9,face:1,
            expected:"minecraft:oak_log[axis=x]".into()};
        let wire=mod_api::encode_payload(&q,1024).unwrap();
        let mut decoded=mod_api::decode_payload::<Wish>(&wire).unwrap();
        assert_eq!((decoded.ticket,&decoded.dimension,&decoded.expected),(72,&q.dimension,&q.expected));
        for (face,at) in [[-2,63,9],[-2,65,9],[-2,64,8],[-2,64,10],[-3,64,9],[-1,64,9]].into_iter().enumerate(){
            decoded.face=face as i32;
            assert_eq!(decoded.hit().unwrap().at,at);
        }
        decoded.x=i32::MAX;
        assert!(decoded.hit().is_none());
        for face in [-1,6,256] {decoded.face=face;assert!(decoded.hit().is_none());}
    }

    #[test]
    fn automatic_state_uses_only_structural_properties_of_the_requested_family(){
        for (name,want) in [
            ("oak_log[axis=x]","axis=x"),("oak_log[axis=y]","axis=y"),("oak_log[axis=z]","axis=z"),
            ("oak_stairs[half=top,facing=north,shape=outer_left,waterlogged=true]","half=top,facing=north"),
            ("oak_stairs[half=bottom,facing=south]","half=bottom,facing=south"),
            ("oak_slab[type=top,waterlogged=true]","type=top"),("oak_slab[type=bottom]","type=bottom"),
            ("oak_trapdoor[half=top,facing=east,open=true,powered=true]","half=top,facing=east"),
            ("oak_trapdoor[half=bottom,facing=west]","half=bottom,facing=west"),
            ("furnace[facing=north,lit=true]","facing=north"),("barrel[facing=up,open=true]","facing=up"),
            ("observer[facing=down,powered=true]","facing=down"),("dispenser[facing=up,triggered=true]","facing=up"),
            ("piston[facing=up,extended=false]","facing=up"),
        ] {
            let name=format!("minecraft:{name}");
            let result=orient(Vec::new(),&name,|mut properties,k,v|{
                properties.push(format!("{k}={v}"));
                Some(properties)
            }).unwrap();
            assert_eq!(result.join(","),want);
            assert!(orient((),&name,|_,_,_|None).is_none());
        }
        for name in ["oak_slab[type=double]","oak_door[half=lower]","piston[facing=north,extended=true]",
            "oak_stairs[half=top]","barrel[facing=bad]","stone","chest[facing=south]"] {
            assert!(orient((),&format!("minecraft:{name}"),|_,_,_|Some(())).is_none());
        }
    }

    #[test]
    fn live_stairs_choose_corners_with_side_guards_and_outer_priority(){
        let north=2;
        for (neighbors,want) in [
            ([None,None,None,None],"straight"),
            ([Some(4),Some(5),None,None],"outer_left"),
            ([Some(5),None,None,None],"outer_right"),
            ([None,Some(4),None,None],"inner_left"),
            ([None,Some(5),None,None],"inner_right"),
            ([Some(4),None,None,Some(2)],"straight"),
            ([None,Some(4),Some(2),None],"straight"),
        ] {assert_eq!(corner(north,|side|Some(neighbors[side as usize-2])),Some(want));}
        assert!(corner(north,|_|None).is_none());
    }
}
