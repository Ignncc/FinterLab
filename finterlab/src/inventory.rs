//! Inventory moves are a single normal hotbar SWAP. The integrated server
//! only witnesses the two slots: it never applies or rolls back a mutation.
use mod_api::{ClientHost, GameMode, Host, IPayloadContext, ItemStack, PayloadCodec,
    PayloadId, PlayerRef, Registrar, ServerHost, ToClient, ToServer};
use std::sync::{Arc,Mutex};
use crate::State;

pub fn protected(s:&ItemStack)->bool {
    s.components().is_some() || s.damage_component().is_some() || s.provenance_flagged()
}

#[derive(Clone,Debug,PartialEq,Eq)]
struct Stack {
    id:String,
    count:u32,
}

impl Stack {
    // Require a lossless description on both sides. Never displace tools,
    // gear, named/modified stacks, unknown items or non-block items.
    fn read(host:&dyn Host,stack:Option<&ItemStack>)->Option<Self>{
        let Some(s)=stack else{return Some(Self{id:String::new(),count:0});};
        let item=s.item();
        let max=host.max_stack_size(item)?;
        if !Self::plain(s.count(),max,protected(s),host.item_block(item).is_some()){return None;}
        Some(Self{id:item.id(host).to_string(),count:s.count()})
    }
    fn plain(count:u32,max:u32,custom:bool,block:bool)->bool {
        block && !custom && max>1 && (1..=max).contains(&count)
    }
}

#[derive(Debug,PartialEq,Eq)]
pub struct Pair {
    pack:u8,
    bar:u8,
    before:[Stack;2],
}
impl Pair {
    pub fn plan(host:&dyn Host,slots:&[Option<ItemStack>],pack:u8,bar:u8)->Option<Self>{
        if slots.len()!=36 {return None;}
        Self::from_slots(pack,bar,|i|Stack::read(host,slots[i].as_ref()))
    }
    fn from_slots(pack:u8,bar:u8,read:impl Fn(usize)->Option<Stack>)->Option<Self>{
        if !valid(pack.into(),bar.into()){return None;}
        let before=[read(pack as usize)?,read(bar as usize)?];
        (before[0].count>0 && before[0].id!=before[1].id).then_some(Self{pack,bar,before})
    }
    #[cfg(test)]
    pub fn example()->Self {
        Self{pack:35,bar:8,before:[Stack{id:"stone".into(),count:64},Stack{id:String::new(),count:0}]}
    }
    pub fn destination(&self)->u8 {self.bar}
    fn expected(&self,after:bool)->[&Stack;2] {
        if after {[&self.before[1],&self.before[0]]}else{[&self.before[0],&self.before[1]]}
    }
    pub fn matches(&self,host:&dyn ClientHost,after:bool)->bool{
        let Some(slots)=host.local_inventory().filter(|v|v.len()==36) else{return false;};
        // A pickup or a late inventory update can make the swap unnecessary
        // while the server checks the pair. Never redirect the original use.
        if !after && let Some(source)=&slots[self.pack as usize]
            && slots[..9].iter().flatten().any(|s|s.item()==source.item() && !protected(s)) {
            return false;
        }
        let [a,b]=self.expected(after);
        Stack::read(host,slots[self.pack as usize].as_ref()).as_ref()==Some(a) &&
            Stack::read(host,slots[self.bar as usize].as_ref()).as_ref()==Some(b)
    }
    pub fn swap(&self,host:&mut dyn ClientHost)->bool {
        // One endpoint is always 0..8: Horizon issues a single SWAP click.
        // Never use the three-click backpack bridge or manipulate the cursor.
        host.swap_inventory_slots(self.pack,self.bar)
    }
    fn check(&self,dimension:String,ticket:i64,after:bool)->Check{
        let [a,b]=self.expected(after);
        Check{ticket,after,dimension,pack:self.pack.into(),bar:self.bar.into(),
            first:a.id.clone(),second:b.id.clone(),n:a.count as i32,m:b.count as i32,ok:false}
    }
    pub fn ask(&self,host:&mut dyn ClientHost,ticket:i64,after:bool)->bool{
        let Some(dimension)=crate::bridge::dimension(host) else{return false};
        let check=self.check(dimension,ticket,after);
        let tx=UP.lock().unwrap_or_else(|e|e.into_inner()).clone();
        tx.is_some_and(|tx|tx.send(host,&check).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stack(id:&str,count:u32)->Stack{Stack{id:id.into(),count}}
    #[test]
    fn stability_newer_preflight_can_only_supersede_an_unused_request(){
        let pair=Pair::example();
        let request=|ticket,after|pair.check("minecraft:overworld".into(),ticket,after);
        let old=request(7,false);
        let new=request(8,false);
        assert!(new.supersedes(&old));
        assert!(!old.supersedes(&new));
        assert!(!new.supersedes(&new));
        assert!(!new.supersedes(&request(7,true)));
        assert!(!request(8,true).supersedes(&old));
    }
    #[test]
    fn inventory_checks_keep_slot_identity_and_phase_across_the_wire(){
        let pair=Pair::example();
        for after in [false,true]{
            let q=pair.check("minecraft:overworld".into(),42,after);
            let wire=mod_api::encode_payload(&q,1024).unwrap();
            let got=mod_api::decode_payload::<Check>(&wire).unwrap();
            assert_eq!((got.ticket,got.pack,got.bar,got.after,got.ok),(42,35,8,after,false));
            let expected=if after {("",0,"stone",64)}else{("stone",64,"",0)};
            assert_eq!((got.first.as_str(),got.n,got.second.as_str(),got.m),expected);
        }
    }
    #[test]
    fn full_inventory_keeps_the_displaced_stack_and_only_uses_one_hotbar_endpoint(){
        let mut full=vec![stack("stone",64);36];
        full[8]=stack("dirt",23);
        let before=full.clone();
        let pair=Pair::from_slots(35,8,|i|Some(full[i].clone())).unwrap();
        assert_eq!(pair.expected(false),[&before[35],&before[8]]);
        full.swap(35,8);
        assert_eq!(pair.expected(true),[&full[35],&full[8]]);
        assert_eq!((&full[35],&full[8]),(&stack("dirt",23),&stack("stone",64)));
        assert_eq!(&full[..8],&before[..8]);
        assert_eq!(&full[9..35],&before[9..35]);
        for (pack,bar) in [(8,0),(9,9),(36,0),(0,35),(35,35)] {
            assert!(Pair::from_slots(pack,bar,|i|Some(full[i].clone())).is_none());
        }
    }
    #[test]
    fn depleted_slot_refills_while_tools_and_custom_stacks_are_protected(){
        assert!(Stack::plain(16,16,false,true));
        for (count,max,custom,block) in [(1,1,false,false),(1,1,false,true),(1,64,false,false),
            (1,64,true,true),(65,64,false,true),(0,64,false,true)]{
            assert!(!Stack::plain(count,max,custom,block));
        }
        let mut slots=vec![None;36];
        slots[9]=Some(stack("stone",7));
        assert!(Pair::from_slots(9,0,|i|slots[i].clone()).is_none());
        slots[0]=Some(stack("",0));
        let pair=Pair::from_slots(9,0,|i|slots[i].clone()).unwrap();
        assert_eq!(pair.expected(true),[&stack("",0),&stack("stone",7)]);
        assert_ne!(pair.expected(true),[&stack("",0),&stack("stone",6)]);
    }
}

fn valid(pack:i32,bar:i32)->bool{(9..36).contains(&pack) && (0..9).contains(&bar)}

#[derive(PayloadCodec)]
struct Check {
    ticket:i64,after:bool,dimension:String,pack:i32,bar:i32,
    first:String,second:String,n:i32,m:i32,ok:bool,
}
impl Check {
    // The client may change aim and replace a preflight before tick end.
    // A submitted SWAP always keeps its place for the final observation.
    fn supersedes(&self,old:&Self)->bool {
        !self.after && !old.after && self.dimension==old.dimension && self.ticket.wrapping_sub(old.ticket)>0
    }
    fn verify(&self,host:&dyn ServerHost,p:PlayerRef)->Option<bool>{
        if !p.is_singleplayer_owner(host) || p.game_mode(host)!=Some(GameMode::Survival) ||
            host.players().server_players().len()!=1 || p.dimension(host)?.to_string()!=self.dimension {
            return None;
        }
        let menu=p.container_menu(host)?;
        if menu.container_id(host)?!=0 || menu.carried(host)?.is_some(){return None;}
        // InventoryMenu: main storage 9..35 and hotbar 36..44.
        let a=Stack::read(host,menu.slot(host,self.pack as usize)?.as_ref())?;
        let b=Stack::read(host,menu.slot(host,36+self.bar as usize)?.as_ref())?;
        Some(a.id==self.first && a.count as i32==self.n && b.id==self.second && b.count as i32==self.m)
    }
}
static UP:Mutex<Option<ToServer<Check>>>=Mutex::new(None);
static DOWN:Mutex<Option<ToClient<Check>>>=Mutex::new(None);
// The incoming payload runs as its sender. MenuRef is unavailable while the
// guest is acting, so inspect it at tick end, after Horizon restores the guest.
static PROBE:Mutex<Option<(PlayerRef,Check)>>=Mutex::new(None);

pub fn tick(host:&mut dyn ServerHost){
    let Some((p,mut q))=PROBE.lock().unwrap_or_else(|e|e.into_inner()).take() else{return};
    q.ok=q.verify(host,p)==Some(true);
    let tx=DOWN.lock().unwrap_or_else(|e|e.into_inner()).clone();
    if let Some(tx)=tx {let _=tx.send(host,p,&q);}
}
pub fn logout(id:u128){
    let mut pending=PROBE.lock().unwrap_or_else(|e|e.into_inner());
    if pending.as_ref().is_some_and(|(p,_)|p.uuid()==id){*pending=None;}
}

pub fn register(r:&mut dyn Registrar,state:Arc<Mutex<State>>){
    let (up,down)=r.payload_handlers().registrar("1").optional().play_bidirectional_typed(
        PayloadId("finterlab:inventory".into()),
        |q:Check,cx:&mut dyn IPayloadContext|{
            if !valid(q.pack,q.bar) || q.ok || q.first.len()>256 || q.second.len()>256 ||
                q.dimension.len()>256 {return Ok(());}
            let Ok(p)=cx.player() else{return Ok(())};
            let Ok(host)=cx.server_host() else{return Ok(())};
            if p.is_singleplayer_owner(host) && p.game_mode(host)==Some(GameMode::Survival){
                let mut pending=PROBE.lock().unwrap_or_else(|e|e.into_inner());
                if pending.as_ref().is_none_or(|(owner,old)|owner.uuid()==p.uuid() && q.supersedes(old)){
                    *pending=Some((p,q));
                }
            }
            Ok(())
        },
        move |q:Check,cx:&mut dyn IPayloadContext|{
            let Ok(host)=cx.client_host() else{return Ok(())};
            if crate::bridge::dimension(host).as_deref()==Some(q.dimension.as_str()){
                state.lock().unwrap_or_else(|e|e.into_inner()).smart.answer(q.ticket,q.after,q.ok);
            }
            Ok(())
        });
    *UP.lock().unwrap_or_else(|e|e.into_inner())=Some(up);
    *DOWN.lock().unwrap_or_else(|e|e.into_inner())=Some(down);
}
