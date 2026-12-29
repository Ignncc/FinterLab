//! One voluntary use on an existing support. Never fabricate a hit in empty air.
use crate::{FinterLab, Language, blueprint, guide, inventory::Pair, scene::Pos, survival::{Guide, Mark, prop}};
use mod_api::{ClientHost, CrosshairTarget, GameMode, HostBlockStates, InteractionAttempt};
use std::sync::Arc;
use crate::orientation::{Look,Rule};

pub const KEY:&str="smart_placement";
pub const SLOT:&str="smart_slot";
pub const AUTO:&str="smart_orientation";
pub const STRICT:&str="smart_strict";
pub const VISUAL:&str="smart_visual";
const WAIT:u8=40;
const LIMIT:usize=8;

#[derive(Clone,Copy,PartialEq,Eq)]
pub(crate) struct Hit { pub support:Pos, pub face:u8, pub at:Pos }

struct Exchange {
    pair:Pair, hit:Hit, index:usize, selected:u8, ticket:i64,
    rule:Rule,
    intent:Option<String>,
    slab_support:Option<mod_api::BlockKey>,
    after:bool, answer:Option<bool>, left:u8, cancelled:bool,
}

struct OrientedUse {
    ticket:i64, hit:Hit, index:usize, expected:String, selected:u8, slot:u8,
    ready:bool, left:u8,
}

#[derive(PartialEq,Debug)]
enum Step { Wait, Swap, Use, VerifyOnly, Stop }

impl Exchange {
    fn aligned(&self,current:Option<Hit>,previous:Look,now:Look)->bool{
        current==Some(self.hit) && (self.intent.is_some() || self.rule.allows(self.hit.face,previous,now))
    }
    fn receive(&mut self,ticket:i64,after:bool,ok:bool){
        if self.ticket==ticket && self.after==after && self.answer.is_none(){self.answer=Some(ok);}
    }
    fn step(&mut self,aimed:bool)->Step {
        self.cancelled|=!aimed;
        if self.cancelled && !self.after {return Step::Stop;}
        match self.answer {
            Some(false)=>Step::Stop,
            Some(true) if self.cancelled=>Step::VerifyOnly,
            Some(true) if self.after=>Step::Use,
            Some(true)=>Step::Swap,
            None if self.left>1=>{self.left-=1;Step::Wait}
            None=>Step::Stop,
        }
    }
    fn submitted(&mut self){
        self.after=true;
        self.left=WAIT;
        self.answer=None;
    }
}

#[derive(Default)]
pub struct Assist {
    pub enabled:bool,
    pub auto:bool,
    pub strict:bool,
    pub visual:bool,
    look:Look,
    cue:Option<Cue>,
    pub slot:u8,
    pub spent:u8,
    claimed:bool,
    pending:Vec<(usize,u8)>,
    message:Option<(Arc<str>,u8,Pos)>,
    exchange:Option<Exchange>,
    oriented:Option<OrientedUse>,
    ticket:i64,
    uncertain:bool,
}

struct Cue {
    index:usize, face:u8, ready:bool, lang:Language, text:Arc<str>,
}

impl Assist {
    pub fn exchanging(&self)->bool {self.exchange.is_some()}
    pub fn inventory_uncertain(&self)->bool {self.uncertain}
    // None means inspect a new press. Held use may only follow vanilla presses.
    fn intercept(&mut self,attempt:InteractionAttempt,armed:bool)->Option<bool>{
        if attempt==InteractionAttempt::Held {return Some(self.claimed);}
        self.claimed=false;
        if !self.enabled {return Some(false);}
        self.message=None;
        (attempt!=InteractionAttempt::Press || !armed).then_some(false)
    }
    pub fn reset(&mut self) {
        self.pending.clear();
        self.message=None;
        self.cue=None;
        self.look=Look::default();
        self.claimed=false;
        self.oriented=None;
        if let Some(op)=self.exchange.take(){self.uncertain|=op.after;}
    }
    pub fn disconnected(&mut self){
        self.reset();
        self.uncertain=false;
        self.spent=0;
    }
    pub fn changed_layer(&mut self){
        self.message=None;
        self.cue=None;
        self.oriented=None;
        // A preflight can be forgotten. Once SWAP was sent, finish checking
        // both slots even if Smart has since been turned off.
        if let Some(op)=&mut self.exchange {
            if op.after {op.cancelled=true;} else {self.exchange=None;}
        }
    }
    pub fn oriented(&mut self,ticket:i64,hit:Hit,expected:&str){
        if let Some(op)=&mut self.oriented && op.ticket==ticket && op.hit==hit && op.expected==expected {
            op.ready=true;
        }
    }
    pub fn answer(&mut self,ticket:i64,after:bool,ok:bool){
        if let Some(op)=&mut self.exchange {op.receive(ticket,after,ok);}
    }
    pub fn targets(&self)->[Option<usize>;LIMIT]{
        std::array::from_fn(|i|self.pending.get(i).map(|p|p.0))
    }
    fn busy(&self,i:usize)->bool{
        self.exchange.is_some() || self.oriented.is_some() || self.pending.len()>=LIMIT || self.spent>=LIMIT as u8 ||
            self.pending.iter().any(|p|p.0==i)
    }
    pub fn notice(&self)->Option<Arc<str>>{
        self.message.as_ref().map(|v|v.0.clone()).or_else(||self.cue.as_ref().map(|c|c.text.clone()))
    }
    fn show(&mut self,[x,y,z]:Pos,text:&str) {
        self.message=Some((format!("{text} · {x} {y} {z}").into(),24,[x,y,z]));
    }
    fn queued(&mut self,index:usize) {
        self.pending.push((index,WAIT));
        self.message=None;
        self.cue=None;
    }
    // send_use_item_on does not predict a placement. Only the ordinary guide
    // scan of the synchronized level can update counts or retire geometry.
    pub fn tick(&mut self,guide:&Guide) {
        if let Some((_,ttl,_))=&mut self.message {
            *ttl-=1;
            if *ttl==0 {self.message=None;}
        }
        self.pending.retain_mut(|(i,left)|{
            *left-=1;
            *left>0 && matches!(guide.view.marks[*i],Mark::Missing|Mark::Unknown)
        });
    }
}

// The ordinary game ray must actually cross the shared face of the two cells.
pub(crate) const FACES:[Pos;6]=[[0,-1,0],[0,1,0],[0,0,-1],[0,0,1],[-1,0,0],[1,0,0]];
fn adjacent(pos:Pos,hit:mod_api::BlockHit)->Option<(Pos,u8)> {
    let face=FACES.iter().position(|&f|f==hit.face)?;
    let mut target=pos;
    for a in 0..3 {
        let t=hit.point[a]-f64::from(pos[a]);
        if hit.inside || !t.is_finite() || match hit.face[a] {
            0=>t<=0. || t>=1.,
            n=>(t-f64::from(n.max(0))).abs()>1e-6,
        } {return None;}
        target[a]=pos[a].checked_add(hit.face[a])?;
    }
    Some((target,face as u8))
}

fn visible_index(guide:&Guide,at:Pos)->Option<usize> {
    let clip=&guide.view.clip;
    let mut local=[0;3];
    for a in 0..3 {
        local[a]=at[a].checked_sub(guide.min[a])?;
        if !(0..clip.span[a]).contains(&local[a]) {return None;}
    }
    let i=blueprint::index(clip.span,local);
    (guide.view.range().contains(&i) && guide.view.marks[i]!=Mark::Outside).then_some(i)
}

// Visual targeting never authorizes a use. Recheck both the adjacent cell
// and the real support, including manual placement and mining.
pub fn outline_targets(host:&dyn ClientHost,g:&Guide)->[Option<usize>;2] {
    let Some(CrosshairTarget::Block{pos,hit,..})=host.crosshair_target() else{return [None;2]};
    let support=[pos.x,pos.y,pos.z];
    [adjacent(support,hit).and_then(|(p,_)|visible_index(g,p)),visible_index(g,support)]
}

fn cell(guide:&Guide,at:Pos)->Option<(usize,&str)> {
    let i=visible_index(guide,at)?;
    let clip=&guide.view.clip;
    if !matches!(guide.view.marks[i],Mark::Missing|Mark::Unknown) {return None;}
    Some((i,&clip.palette[usize::from(clip.data[i].checked_sub(1)?)]))
}

#[derive(Debug,PartialEq)]
enum Material { Bar(u8), Pack(u8), Missing }
fn locate(selected:u8,mut matches:impl FnMut(usize)->bool)->Material {
    if selected<9 && matches(selected as usize){return Material::Bar(selected);}
    match (0..36).find(|&i|i!=usize::from(selected) && matches(i)) {
        Some(i) if i<9=>Material::Bar(i as u8),
        Some(i)=>Material::Pack(i as u8),
        None=>Material::Missing,
    }
}

fn aim(host:&dyn ClientHost)->Option<(Hit,mod_api::BlockKey)>{
    if !host.playing() || !host.window_focused() || !host.mouse_grabbed() || host.mod_screen().is_some()
        || guide::mode(host)!=Some(GameMode::Survival)
        || !host.client_session().client_server()?.integrated_local {return None;}
    let CrosshairTarget::Block{pos,state,hit}=host.crosshair_target()? else{return None};
    let support=[pos.x,pos.y,pos.z];
    let (at,face)=adjacent(support,hit)?;
    if host.block_states().replaceable(state)? || host.block_states().has_block_entity(state)? {return None;}
    Some((Hit{support,face,at},state.block()))
}

fn empty(host:&dyn ClientHost,at:Pos)->bool{
    host.client_session().client_level().filter(|l|l.is_loaded(host,at))
        .and_then(|l|l.block_state(host,at)).and_then(|s|host.block_states().is_air(s))==Some(true)
}

fn connections(host:&dyn ClientHost,at:Pos,rule:Rule,spent:&mut u8)->bool {
    let Rule::Chest(facing)=rule else{return true};
    let Some(level)=host.client_session().client_level() else{return false};
    crate::orient_use::single_clear(at,facing,|pos|{
        if !level.is_loaded(host,pos){return None;}
        *spent+=1;
        host.block_state_string(level.block_state(host,pos)?)
    })
}

fn missing(lang:Language,item:impl std::fmt::Display)->String {
    format!("{} · {item}",lang.text("Falta","Missing"))
}

fn prepare(host:&dyn ClientHost,expected:&str,rule:Rule,support:mod_api::BlockKey,refill:u8,lang:Language)
    ->Result<(u8,u8,Option<Pair>),String> {
    let manual=lang.text("Usa colocación manual para este bloque","Place this block manually");
    if prop(expected,"half")==Some("upper") || prop(expected,"part")==Some("head") {return Err(manual.into());}
    let block=host.block_state_id(expected).ok_or(manual)?.block();
    // A matching slab can merge into the support, leaving the target empty.
    if matches!(rule,Rule::Slab(_)) && block==support {
        return Err(lang.text("Usa otro apoyo","Use another support").into());
    }
    let item=host.block_item(block).ok_or(manual)?;
    // Exclude ambiguous mappings (wall variants), fluids and non-block items.
    if host.item_block(item)!=Some(block) {return Err(manual.into());}
    let unavailable=lang.text("No se pudo seleccionar el material","Could not select material");
    let selected=host.local_selected_slot().filter(|s|*s<9).ok_or(unavailable)?;
    let slots=host.local_inventory().filter(|v|v.len()==36).ok_or(unavailable)?;
    let mut protected=false;
    match locate(selected,|i|slots[i].as_ref().is_some_and(|s|{
        if s.count()==0 || s.item()!=item {return false;}
        if crate::inventory::protected(s) {protected=true;return false;}
        true
    })) {
        Material::Bar(slot)=>Ok((selected,slot,None)),
        Material::Pack(pack) if refill>0=>{
            let pair=Pair::plan(host,&slots,pack,refill-1).ok_or_else(||format!("{} {refill} · {}",
                lang.text("Revisa ranura","Check slot"),item.id(host)))?;
            Ok((selected,refill-1,Some(pair)))
        }
        Material::Pack(_)=>Err(format!("{} · {}",lang.text("Pasa a la barra","Move to hotbar"),item.id(host))),
        Material::Missing if protected=>Err(manual.into()),
        Material::Missing=>Err(missing(lang,item.id(host))),
    }
}

fn use_once(host:&mut dyn ClientHost,hit:Hit,selected:u8,slot:u8,lang:Language)->Result<(),String>{
    let unavailable=lang.text("No se pudo seleccionar el material","Could not select material");
    if slot!=selected {
        host.select_hotbar_slot(slot).map_err(|_|unavailable)?;
        if host.local_selected_slot()!=Some(slot){return Err(unavailable.into());}
    }
    if !host.send_use_item_on(hit.support,hit.face,false) {
        return Err(lang.text("Uso no enviado · Sigue pendiente","Use not sent · Still pending").into());
    }
    Ok(())
}

#[derive(Debug,PartialEq)]
enum Route { Ordinary, Block, Smart }

fn route(rule:Rule,auto:bool,strict:bool,conflict:bool)->Route {
    if rule==Rule::Plain {return Route::Smart;}
    if !auto {return Route::Ordinary;}
    if rule.automatic() && !conflict {return Route::Smart;}
    if strict {Route::Block}else{Route::Ordinary}
}

impl FinterLab {
    pub fn read_smart(&self,host:&dyn ClientHost)->bool {
        let enabled=host.setting_bool(KEY).unwrap_or(false);
        let auto=host.setting_bool(AUTO).unwrap_or(true);
        let strict=host.setting_bool(STRICT).unwrap_or(false);
        let visual=host.setting_bool(VISUAL).unwrap_or(true);
        let slot=host.setting_f64(SLOT).filter(|v|v.is_finite() && (0.0..=9.0).contains(v))
            .map_or(0,|v|v.round() as u8);
        let mut st=self.state();
        if !enabled || st.smart.slot!=slot || st.smart.auto!=auto || st.smart.strict!=strict {
            st.smart.changed_layer();
        }
        st.smart.auto=auto;
        st.smart.strict=strict;
        st.smart.visual=visual;
        if !visual {st.smart.cue=None;}
        st.smart.slot=slot;
        st.smart.enabled=enabled;
        if !enabled {st.smart.look=Look::default();}
        enabled
    }

    // Manual hints sample the player, never the F5 camera.
    pub fn tick_orientation(&self,host:&dyn ClientHost) {
        let visual={
            let mut st=self.state();
            if !st.smart.enabled || !st.survival || st.guide.is_none() || !st.keys.armed {
                st.smart.cue=None;
                st.smart.look=Look::default();
                return;
            }
            st.smart.visual
        };
        let now=Look::read(host.local_rotation());
        let target=if visual {aim(host)}else{None};
        let mut st=self.state();
        let previous=std::mem::replace(&mut st.smart.look,now);
        let lang=st.lang;
        let Some((hit,support,(index,name)))=target.and_then(|(h,b)|Some((h,b,cell(st.guide.as_ref()?,h.at)?))) else {
            st.smart.cue=None;
            return;
        };
        let rule=Rule::read(name);
        if rule==Rule::Plain || st.smart.pending.iter().any(|p|p.0==index) {
            st.smart.cue=None;
            return;
        }
        let face=hit.face;
        let merge=matches!(rule,Rule::Slab(_)) && host.block_state_id(name).is_some_and(|s|s.block()==support);
        let automatic=st.smart.auto && rule.automatic() && !merge;
        let ready=automatic || (!st.smart.auto && rule.allows(face,previous,now));
        if st.smart.cue.as_ref().is_some_and(|c|(c.index,c.face,c.ready,c.lang)==(index,face,ready,lang)){return;}
        let prefix=if automatic {lang.text("Automática · ","Automatic · ")}
            else if st.smart.auto && st.smart.strict {lang.text("Estricta · Bloqueado · ","Strict · Blocked · ")}
            else {lang.text("A mano · ","Manual · ")};
        let hint=if !st.smart.auto && rule.automatic() && !ready {
            rule.hint(name,face,lang)
        }else{crate::survival::orientation(name,lang)};
        let [x,y,z]=hit.at;
        let text=format!("{prefix}{hint} · {x} {y} {z}").into();
        st.smart.cue=Some(Cue{index,face,ready,lang,text});
    }
    pub fn toggle_smart(&self,host:&mut dyn ClientHost)->Result<bool,String>{
        let enable=!self.state().smart.enabled;
        host.set_setting(crate::shelf::ID,KEY,if enable {"true"}else{"false"});
        if self.read_smart(host)!=enable {
            return Err(self.state().lang.text("No se pudo guardar el ajuste.","Could not save setting.").into());
        }
        Ok(enable)
    }

    // A claimed press replaces the vanilla use, including its off-hand and
    // held repeats. A fresh press elsewhere restores normal behaviour.
    pub fn smart_use(&self,host:&mut dyn ClientHost,attempt:InteractionAttempt)->bool {
        {
            let mut st=self.state();
            if !st.survival || st.guide.is_none() || st.build.is_some(){return false;}
            let armed=st.keys.armed;
            if let Some(cancel)=st.smart.intercept(attempt,armed){return cancel;}
        }
        let Some((hit,support))=aim(host) else{
            let mut st=self.state();
            st.smart.oriented=None;
            if let Some(op)=&mut st.smart.exchange {op.cancelled=true;}
            return false;
        };
        let at=hit.at;
        let (index,expected,serial,lang,refill,rule)={
            let mut st=self.state();
            if st.smart.oriented.as_ref().is_some_and(|op|op.hit!=hit){st.smart.oriented=None;}
            if let Some(op)=&mut st.smart.exchange && op.hit!=hit {
                // No click has been sent during preflight, so a newer aim can
                // supersede it. After SWAP we must finish verification first.
                if op.after {op.cancelled=true;} else {st.smart.exchange=None;}
            }
            let Some((i,name))=st.guide.as_ref().and_then(|g|cell(g,at)) else{return false};
            let rule=Rule::read(name);
            let merge=matches!(rule,Rule::Slab(_)) && host.block_state_id(name).is_some_and(|s|s.block()==support);
            // Let Horizon handle an unsupported block with the original hit
            // and held item. Never start a swap or a second use for it.
            if route(rule,st.smart.auto,st.smart.strict,merge)==Route::Ordinary
                && st.smart.exchange.is_none() && st.smart.oriented.is_none() && !st.smart.uncertain {
                return false;
            }
            if st.smart.uncertain {
                let lang=st.lang;
                st.smart.show(at,lang.text("Reabre el mundo para sincronizar","Reopen world to sync"));
                st.smart.claimed=true;
                return true;
            }
            if st.smart.busy(i) {
                let lang=st.lang;
                st.smart.claimed=true;
                st.smart.show(at,lang.text("Confirmación pendiente","Confirmation pending"));
                return true;
            }
            let name=name.to_owned();
            let conflict=merge || (st.smart.auto && !connections(host,at,rule,&mut st.smart.spent));
            match route(rule,st.smart.auto,st.smart.strict,conflict) {
                Route::Ordinary=>return false,
                Route::Block=>{
                    let lang=st.lang;
                    st.smart.claimed=true;
                    st.smart.show(at,if merge {lang.text("Usa otro apoyo","Use another support")}
                        else if conflict {lang.text("Revisa la conexión del cofre","Check chest connection")}
                        else {lang.text("Estricta · Coloca en modo manual","Strict · Switch to manual")});
                    return true;
                }
                Route::Smart=>{}
            }
            st.smart.spent+=1;
            st.smart.claimed=true;
            (i,name,st.serial,st.lang,st.smart.slot,rule)
        };
        let intent=rule.automatic().then_some(expected.as_str());
        if !empty(host,at) {return true;}
        let reason=match prepare(host,&expected,rule,support,refill,lang) {
            Err(reason)=>reason,
            Ok((selected,slot,None))=>{
                self.dispatch_use(host,hit,index,selected,slot,intent);
                return true;
            }
            Ok((selected,_,Some(pair)))=>{
                let ticket={
                    let mut st=self.state();
                    st.smart.ticket=st.smart.ticket.wrapping_add(1);
                    st.smart.ticket
                };
                if pair.ask(host,ticket,false){
                    let mut st=self.state();
                    if st.serial==serial && st.smart.enabled {
                        let slab_support=matches!(rule,Rule::Slab(_)).then_some(support);
                        st.smart.exchange=Some(Exchange{pair,hit,index,selected,ticket,rule,intent:intent.map(str::to_owned),slab_support,after:false,
                            answer:None,left:WAIT,cancelled:false});
                        st.smart.show(at,lang.text("Comprobando inventario","Checking inventory"));
                    }
                    return true;
                }
                lang.text("Usa la barra manualmente","Use hotbar manually").into()
            }
        };
        let mut st=self.state();
        if st.serial==serial && st.smart.enabled {
            st.smart.show(at,&reason);
        }
        true
    }

    fn dispatch_use(&self,host:&mut dyn ClientHost,hit:Hit,index:usize,selected:u8,slot:u8,intent:Option<&str>){
        let lang=self.state().lang;
        if let Some(name)=intent {
            let ticket={
                let mut st=self.state();
                st.smart.ticket=st.smart.ticket.wrapping_add(1);
                st.smart.ticket
            };
            if crate::orient_use::request(host,hit,name,ticket){
                let mut st=self.state();
                st.smart.oriented=Some(OrientedUse{ticket,hit,index,expected:name.into(),selected,slot,ready:false,left:WAIT});
                st.smart.show(hit.at,lang.text("Orientando","Orienting"));
            }else{
                self.state().smart.show(hit.at,lang.text("Orientación no disponible","Orientation unavailable"));
            }
            return;
        }
        let result=use_once(host,hit,selected,slot,lang);
        let mut st=self.state();
        match result {
            Ok(())=>st.smart.queued(index),
            Err(reason)=>st.smart.show(hit.at,&reason),
        }
    }

    fn finish_orientation(&self,host:&mut dyn ClientHost,mut op:OrientedUse,lang:Language){
        let at=op.hit.at;
        let valid={
            let st=self.state();
            st.keys.armed && st.smart.enabled && st.smart.auto && st.survival && st.build.is_none()
                && st.guide.as_ref().and_then(|g|cell(g,at))==Some((op.index,op.expected.as_str()))
        };
        let Some((_,support))=aim(host).filter(|(h,_)|valid && *h==op.hit && host.local_selected_slot()==Some(op.selected))
            else {self.state().smart.message=None;return;};
        if !op.ready {
            op.left-=1;
            let mut st=self.state();
            if op.left>0 {st.smart.oriented=Some(op);}
            else {st.smart.show(at,lang.text("Orientación sin confirmar","Orientation not confirmed"));}
            return;
        }
        self.state().smart.spent+=1;
        let rule=Rule::read(&op.expected);
        if !empty(host,at) || !connections(host,at,rule,&mut self.state().smart.spent)
            || !matches!(prepare(host,&op.expected,rule,support,0,lang),
            Ok((_,slot,None)) if slot==op.slot) {
            self.state().smart.show(at,lang.text("Destino o material cambiado","Target or item changed"));
            return;
        }
        self.dispatch_use(host,op.hit,op.index,op.selected,op.slot,None);
    }

    pub fn tick_inventory(&self,host:&mut dyn ClientHost){
        let (operation,armed,lang)={
            let mut st=self.state();
            if let Some(op)=st.smart.oriented.take(){
                let lang=st.lang;
                drop(st);
                self.finish_orientation(host,op,lang);
                return;
            }
            if st.smart.exchange.is_none() && st.smart.message.is_none(){return;}
            (st.smart.exchange.take(),st.keys.armed,st.lang)
        };
        let current=if armed {aim(host)}else{None};
        let Some(mut op)=operation else {
            let mut st=self.state();
            if st.smart.message.as_ref().is_some_and(|m|Some(m.2)!=current.map(|(h,_)|h.at) ||
                st.guide.as_ref().and_then(|g|cell(g,m.2)).is_none()){
                st.smart.message=None;
            }
            return;
        };
        let at=op.hit.at;
        let now=Look::read(host.local_rotation());
        let same={
            let st=self.state();
            let target=st.guide.as_ref().and_then(|g|cell(g,at));
            target.is_some_and(|(i,name)|i==op.index && op.intent.as_deref().is_none_or(|s|s==name))
                && op.aligned(current.map(|c|c.0),st.smart.look,now)
        };
        let aimed=same && current.is_some_and(|(_,block)|op.slab_support.is_none_or(|b|b==block))
            && host.local_selected_slot()==Some(op.selected);
        if !aimed {self.state().smart.message=None;}
        let step=op.step(aimed);
        if step==Step::Wait {self.state().smart.exchange=Some(op);return;}
        if op.cancelled && !op.after {self.state().smart.message=None;return;}
        if step==Step::Stop || !op.pair.matches(host,op.after) {
            self.stop_inventory(op.after,at,lang);
            if !aimed {self.state().smart.message=None;}
            return;
        }
        if step==Step::VerifyOnly {self.state().smart.message=None;return;}
        self.state().smart.spent+=1;
        if !empty(host,at) || !connections(host,at,op.rule,&mut self.state().smart.spent){
            self.state().smart.message=None;return;
        }
        if step==Step::Swap {
            if !op.pair.swap(host) {
                self.stop_inventory(!op.pair.matches(host,false),at,lang);
                return;
            }
            if !op.pair.matches(host,true) || !op.pair.ask(host,op.ticket,true) {
                self.stop_inventory(true,at,lang);
                return;
            }
            op.submitted();
            self.state().smart.exchange=Some(op);
            return;
        }
        // Only a matching second server observation and a fresh local read
        // can release this press. Clearing the job prevents replay.
        self.dispatch_use(host,op.hit,op.index,op.selected,op.pair.destination(),op.intent.as_deref());
    }

    fn stop_inventory(&self,uncertain:bool,at:Pos,lang:Language){
        let mut st=self.state();
        st.smart.uncertain|=uncertain;
        let reason=if uncertain {lang.text("Reabre el mundo para sincronizar","Reopen world to sync")}
            else {lang.text("Intercambio cancelado · Usa la barra","Swap cancelled · Use hotbar")};
        st.smart.show(at,reason);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{blueprint::Blueprint,survival::compare};
    use mod_api::BlockHit;

    fn exchange()->Exchange{
        Exchange{pair:Pair::example(),hit:Hit{at:[0,1,0],support:[0;3],face:1},
            index:0,selected:1,ticket:7,rule:Rule::Plain,intent:None,slab_support:None,after:false,answer:None,left:WAIT,cancelled:false}
    }

    #[test]
    fn stability_toggle_preserves_verification_and_consumes_held_use(){
        use InteractionAttempt::*;
        let app=FinterLab::default();
        let host=SimulatedClient::default();
        let mut op=exchange();
        op.submitted();
        {
            let mut st=app.state();
            st.smart.enabled=true;
            st.smart.claimed=true;
            st.smart.queued(3);
            st.smart.exchange=Some(op);
        }
        assert!(!app.read_smart(&host));
        let mut st=app.state();
        let a=&mut st.smart;
        assert!(a.exchanging() && !a.uncertain);
        assert_eq!(a.intercept(Held,true),Some(true));
        assert_eq!(a.intercept(Press,true),Some(false));
        assert_eq!(a.intercept(Held,true),Some(false));
        a.enabled=true;
        a.answer(7,true,true);
        assert_eq!(a.exchange.take().unwrap().step(true),Step::VerifyOnly);
        assert!(a.busy(3) && !a.busy(4));
        a.disconnected();
        a.answer(7,true,true);
        assert!(!a.busy(3) && !a.uncertain);
    }

    #[test]
    fn stability_one_observation_per_target_across_layer_and_global_scans(){
        let clip=crate::format::decode(include_bytes!("../../ci/plan/FinterLab-Test.schem"),false).unwrap();
        let mut g=Guide::new(clip.into(),[0;3],(-64,384)).unwrap();
        let mut a=Assist::default();
        let ids:Vec<_>=g.view.clip.data.iter().enumerate().filter_map(|(i,&id)|(id!=0).then_some(i)).collect();
        for &i in &ids[..LIMIT] {a.queued(i);}
        assert!(a.busy(ids[LIMIT]));
        g.change(1);
        g.view.selected=Some(ids[8]);
        let mut seen=vec![];
        g.scan_priority(a.targets().into_iter().flatten(),8,|pos,_|{
            seen.push(pos);
            if pos==[0;3] {Mark::Missing}else{Mark::Done}
        });
        a.tick(&g);
        assert_eq!(seen.len(),16);
        assert_eq!((g.total.done,g.current().done,a.pending.len()),(15,11,1));
        assert_eq!(g.stock.all.iter().map(|m|m.need).sum::<usize>(),1);
        g.change(0);
        seen.clear();
        g.scan_priority([ids[0],ids[0]],0,|pos,_|{seen.push(pos);Mark::Done});
        a.tick(&g);
        assert_eq!((seen.len(),g.total.done,g.changed.len()),(16,16,1));
        assert!(a.pending.is_empty());
    }

    #[test]
    fn incompatible_look_no_longer_blocks_automatic_refill_but_changing_target_does(){
        let name="minecraft:oak_stairs[half=top,facing=north]";
        let rule=Rule::read(name);
        let mut op=Exchange{rule,intent:Some(name.into()),..exchange()};
        let south=Look::read(Some([0.,10.]));
        let west=Look::read(Some([90.,10.]));
        assert!(!rule.allows(op.hit.face,south,west));
        for strict in [false,true] {assert_eq!(route(rule,true,strict,false),Route::Smart);}
        op.receive(7,false,true);
        assert_eq!(op.step(op.aligned(Some(op.hit),south,west)),Step::Swap);
        op.submitted();
        op.receive(7,true,true);
        assert_eq!(op.step(op.aligned(None,west,west)),Step::VerifyOnly);
    }

    #[test]
    fn unsupported_or_merging_blocks_pass_original_click_only_in_permissive_or_manual_mode(){
        for (rule,merge) in [(Rule::Manual,false),(Rule::Slab(true),true)] {
            assert_eq!(route(rule,true,true,merge),Route::Block);
            assert_eq!(route(rule,true,false,merge),Route::Ordinary);
            assert_eq!(route(rule,false,true,merge),Route::Ordinary);
        }
        assert_eq!(route(Rule::Axis(0),false,false,false),Route::Ordinary);
        assert_eq!(route(Rule::Plain,false,true,false),Route::Smart);
    }

    #[test]
    fn orientation_reply_cannot_release_a_different_or_cancelled_press(){
        let hit=exchange().hit;
        let name="minecraft:oak_log[axis=z]";
        let mut a=Assist::default();
        for disconnect in [false,true]{
            a.oriented=Some(OrientedUse{ticket:8,hit,index:1,expected:name.into(),selected:0,slot:1,ready:false,left:WAIT});
            a.oriented(7,hit,name);
            a.oriented(8,Hit{face:0,..hit},name);
            a.oriented(8,hit,"minecraft:oak_log[axis=x]");
            assert!(a.busy(1) && !a.oriented.as_ref().unwrap().ready);
            a.oriented(8,hit,name);
            assert!(a.oriented.as_ref().unwrap().ready && a.pending.is_empty());
            if disconnect {a.disconnected();}else{a.changed_layer();}
            a.oriented(8,hit,name);
            assert!(!a.busy(1) && a.pending.is_empty());
        }
    }

    #[derive(Default)]
    struct SimulatedClient {
        slots:[u8;2], selected:u8, blocked:bool,
    }
    impl mod_api::Host for SimulatedClient {}
    mod_api::impl_host_areas!(SimulatedClient);
    impl mod_api::ClientHost for SimulatedClient {}
    mod_api::impl_client_host_areas!(SimulatedClient,except(players,config));
    impl mod_api::prelude::ConfigClientHost for SimulatedClient {
        fn setting_bool(&self,key:&str)->Option<bool>{(key==KEY).then_some(false)}
        fn setting_f64(&self,key:&str)->Option<f64>{(key==SLOT).then_some(9.)}
    }
    impl mod_api::prelude::PlayersClientHost for SimulatedClient {
        fn local_selected_slot(&self)->Option<u8>{Some(self.selected)}
        fn select_hotbar_slot(&mut self,slot:u8)->Result<(),mod_api::HotbarSlotError>{
            self.selected=slot;
            Ok(())
        }
        fn swap_inventory_slots(&mut self,pack:u8,bar:u8)->bool{
            assert_eq!((pack,bar),(35,8));
            if self.blocked {return false;}
            self.slots.swap(0,1);
            true
        }
        fn send_use_item_on(&mut self,pos:Pos,face:u8,offhand:bool)->bool {
            assert_eq!((pos,face,offhand,self.selected),([0;3],1,false,8));
            if self.blocked || self.slots[1]==0 {return false;}
            self.slots[1]-=1;
            true
        }
    }

    #[test]
    fn special_blocks_smart_refill_and_manual_fallback(){
        let [chest,lectern]=crate::special::universal();
        for name in [&chest,&lectern] {
            let rule=Rule::read(name);
            assert_eq!(route(rule,true,false,false),Route::Smart);
            assert_eq!(route(rule,true,true,false),Route::Smart);
            assert_eq!(route(rule,false,false,false),Route::Ordinary);
            let mut op=Exchange{rule,intent:Some(name.clone()),..exchange()};
            let mut host=SimulatedClient{slots:[2,0],..Default::default()};
            op.receive(7,false,true);
            assert_eq!(op.step(true),Step::Swap);
            assert!(op.pair.swap(&mut host));
            op.submitted();
            assert_eq!(op.step(true),Step::Wait);
            op.receive(7,true,true);
            assert_eq!(op.step(true),Step::Use);
            assert_eq!(host.slots,[0,2]);
            use_once(&mut host,op.hit,0,op.pair.destination(),Language::English).unwrap();
            assert_eq!(host.slots,[0,1]);
            host.blocked=true;
            assert!(use_once(&mut host,op.hit,8,8,Language::English).is_err());
            assert_eq!(host.slots,[0,1]);
        }
        for (name,conflict) in [(chest.clone(),true),(chest.replace("single","left"),false),
            (chest.replace("chest","trapped_chest"),false)] {
            assert_eq!(route(Rule::read(&name),true,false,conflict),Route::Ordinary);
            assert_eq!(route(Rule::read(&name),true,true,conflict),Route::Block);
        }
    }

    #[test]
    fn one_swap_and_one_use_consume_one_unit_only_on_simulated_acceptance(){
        let mut host=SimulatedClient{slots:[64,0],blocked:true,..Default::default()};
        let op=exchange();
        assert!(!op.pair.swap(&mut host));
        assert_eq!(host.slots,[64,0]);
        host.blocked=false;
        assert!(op.pair.swap(&mut host));
        assert_eq!(host.slots,[0,64]);
        let lang=Language::English;
        use_once(&mut host,op.hit,0,op.pair.destination(),lang).unwrap();
        assert_eq!(host.slots,[0,63]);
        host.blocked=true;
        assert!(use_once(&mut host,op.hit,8,8,lang).is_err());
        assert_eq!(host.slots,[0,63]);
    }

    #[test]
    fn redirected_or_cancelled_refills_never_spend_a_block_or_replay_on_reconnect(){
        let mut host=SimulatedClient{slots:[64,0],..Default::default()};
        let south=Look::read(Some([0.,15.]));
        let west=Look::read(Some([90.,15.]));
        let mut op=exchange();
        op.rule=Rule::read("minecraft:oak_stairs[half=bottom,facing=south]");
        assert!(!op.aligned(None,south,south));
        assert!(!op.aligned(Some(Hit{at:[1,1,0],..op.hit}),south,south));
        op.receive(7,false,true);
        assert_eq!(op.step(op.aligned(Some(op.hit),south,west)),Step::Stop);
        assert_eq!(host.slots,[64,0]);
        let mut op=Exchange{rule:op.rule,..exchange()};
        op.receive(7,false,true);
        assert_eq!(op.step(op.aligned(Some(op.hit),south,south)),Step::Swap);
        assert!(op.pair.swap(&mut host));
        op.submitted();
        assert_eq!(op.step(op.aligned(Some(op.hit),south,west)),Step::Wait);
        op.receive(7,true,true);
        assert_eq!(op.step(op.aligned(Some(op.hit),south,south)),Step::VerifyOnly);
        let mut a=Assist{exchange:Some(op),enabled:true,slot:9,..Default::default()};
        a.disconnected();
        a.answer(7,true,true);
        assert!(a.exchange.is_none() && a.enabled && a.slot==9);
        assert_eq!(host.slots,[0,64]);
    }

    #[test]
    fn layer_switch_cancels_the_use_even_after_a_successful_swap(){
        let mut op=exchange();
        op.submitted();
        let mut a=Assist{exchange:Some(op),..Default::default()};
        a.show([0;3],"Old target");
        a.changed_layer();
        a.answer(7,true,true);
        assert!(a.notice().is_none());
        assert_eq!(a.exchange.as_mut().unwrap().step(true),Step::VerifyOnly);
    }

    #[test]
    fn missing_material_notice_is_localized_and_clears_on_next_press(){
        assert_eq!(locate(4,|_|false),Material::Missing);
        for (lang,word) in [(Language::English,"Missing"),(Language::Spanish,"Falta")] {
            let mut a=Assist{enabled:true,..Default::default()};
            a.show([-1,65,2],&missing(lang,"minecraft:oak_log"));
            assert_eq!(&*a.notice().unwrap(),format!("{word} · minecraft:oak_log · -1 65 2"));
            assert_eq!(a.intercept(InteractionAttempt::Press,true),None);
            assert!(a.notice().is_none() && a.exchange.is_none() && a.pending.is_empty());
        }
    }

    #[test]
    fn refill_consumption_and_progress_depend_on_separate_confirmations(){
        let mut host=SimulatedClient{slots:[64,0],..Default::default()};
        let mut op=exchange();
        let name="minecraft:oak_log[axis=y]";
        op.rule=Rule::read(name);
        let mut a=Assist{enabled:true,..Default::default()};
        let clip=Blueprint::new([1;3],vec![name.into()],vec![1]).unwrap();
        let mut g=Guide::new(Arc::new(clip),op.hit.at,(-64,384)).unwrap();
        let aimed=op.aligned(Some(op.hit),Look::default(),Look::default());
        op.receive(7,false,true);
        assert_eq!(op.step(aimed),Step::Swap);
        assert!(op.pair.swap(&mut host));
        op.submitted();
        op.receive(7,true,true);
        assert_eq!(op.step(aimed),Step::Use);
        // Simulate an enqueued but refused use: no authoritative change.
        a.queued(0);
        for _ in 0..WAIT {
            assert!(a.busy(0));
            g.scan(|_,_|Mark::Missing);
            a.tick(&g);
            assert_eq!((g.total.done,host.slots),(0,[0,64]));
        }
        assert!(!a.busy(0));
        assert_eq!(a.intercept(InteractionAttempt::Press,true),None);
        a.claimed=true;
        use_once(&mut host,op.hit,0,8,Language::English).unwrap();
        a.queued(0);
        assert_eq!(a.intercept(InteractionAttempt::Held,true),Some(true));
        assert!(a.busy(0));
        assert_eq!((g.total.done,host.slots),(0,[0,63]));
        g.scan(|_,s|compare(s,name));
        a.tick(&g);
        assert_eq!((g.total.done,host.slots),(1,[0,63]));
        assert!(a.pending.is_empty());
    }

    #[test]
    fn only_two_fresh_confirmations_can_release_a_refill_use(){
        let mut op=exchange();
        op.receive(6,false,true);
        op.receive(7,true,true);
        assert_eq!(op.step(true),Step::Wait);
        op.receive(7,false,true);
        assert_eq!(op.step(true),Step::Swap);
        op.submitted();
        op.receive(7,false,true);
        assert_eq!(op.step(true),Step::Wait);
        op.receive(7,true,true);
        assert_eq!(op.step(true),Step::Use);
    }

    #[test]
    fn rejection_timeout_disconnect_or_changed_aim_never_release_a_use(){
        for after in [false,true] {
            let mut op=exchange();
            if after {op.submitted();}
            op.receive(7,after,false);
            op.receive(7,after,true);
            assert_eq!(op.step(true),Step::Stop);
            let mut op=exchange();
            if after {op.submitted();}
            for _ in 1..WAIT {assert_eq!(op.step(true),Step::Wait);}
            assert_eq!(op.step(true),Step::Stop);
            let mut op=exchange();
            if after {op.submitted();}
            op.receive(7,after,true);
            assert_eq!(op.step(false),if after {Step::VerifyOnly}else{Step::Stop});
            let mut a=Assist{exchange:Some(op),ticket:7,..Default::default()};
            assert!(a.busy(1));
            a.reset();
            assert_eq!(a.uncertain,after);
            a.disconnected();
            a.answer(7,after,true);
            assert!(a.exchange.is_none() && !a.uncertain && a.ticket==7);
        }
    }

    #[test]
    fn consecutive_targets_are_independent_and_never_double_counted(){
        let clip=Blueprint::new([100,30,100],vec!["minecraft:stone".into()],vec![1;300_000]).unwrap();
        let mut g=Guide::new(Arc::new(clip),[0;3],(-64,384)).unwrap();
        g.change(1);
        let mut a=Assist::default();
        for i in 0..LIMIT {
            assert!(!a.busy(i));
            a.queued(i);
            assert!(a.busy(i));
        }
        assert!(a.busy(LIMIT));
        let mut reads=0;
        g.scan_priority(a.targets().into_iter().flatten(),9,|[x,y,z],_|{
            reads+=1;
            if (1..8).contains(&x) && y==0 && z==0 {Mark::Done}else{Mark::Missing}
        });
        a.tick(&g);
        assert!(reads<=183);
        assert_eq!((g.total.done,g.changed.len()),(7,7));
        assert!(a.busy(0) && !a.busy(7));
        assert_eq!(a.pending.len(),1);
    }

    #[test]
    fn ray_must_cross_an_outer_face_in_the_active_layer(){
        let p=[-1,63,4];
        for (id,(normal,target)) in [
            ([0,-1,0],[-1,62,4]),([0,1,0],[-1,64,4]),([0,0,-1],[-1,63,3]),
            ([0,0,1],[-1,63,5]),([-1,0,0],[-2,63,4]),([1,0,0],[0,63,4])
        ].into_iter().enumerate(){
            let point=std::array::from_fn(|i|f64::from(p[i])+0.5+0.5*f64::from(normal[i]));
            assert_eq!(adjacent(p,BlockHit::new(point,normal,false)),Some((target,id as u8)));
            assert_eq!(adjacent(p,BlockHit::new(point,normal,true)),None);
        }
        for point in [[-0.5,63.5,4.5],[-1.,64.,4.5],[f64::NAN,64.,4.5]]{
            assert_eq!(adjacent(p,BlockHit::new(point,[0,1,0],false)),None);
        }
        let clip=Blueprint::new([2,2,1],vec!["minecraft:stone".into()],vec![1,0,1,1]).unwrap();
        let mut g=Guide::new(Arc::new(clip),[-1,64,4],(-64,384)).unwrap();
        g.change(1);
        assert_eq!(cell(&g,[-1,64,4]),Some((0,"minecraft:stone")));
        for pos in [[0,64,4],[1,64,4],[-1,65,4],[i32::MAX,64,4]] {assert_eq!(cell(&g,pos),None);}
        for mark in [Mark::Done,Mark::Wrong,Mark::Reorient] {
            g.scan(|_,_|mark);
            assert_eq!(cell(&g,[-1,64,4]),None);
        }
    }

    #[test]
    fn prefer_held_then_hotbar_before_refill(){
        assert_eq!(locate(8,|i|[0,8,9].contains(&i)),Material::Bar(8));
        assert_eq!(locate(3,|i|[8,9].contains(&i)),Material::Bar(8));
        assert_eq!(locate(0,|i|i==35),Material::Pack(35));
        assert_eq!(locate(0,|i|i==36),Material::Missing);
    }

    #[test]
    fn only_fresh_armed_presses_may_start_a_use(){
        use InteractionAttempt::*;
        let mut a=Assist::default();
        assert_eq!(a.intercept(Press,true),Some(false));
        a.enabled=true;
        assert_eq!(a.intercept(Press,false),Some(false));
        assert_eq!(a.intercept(Press,true),None);
        a.claimed=true;
        assert_eq!(a.intercept(Held,true),Some(true));
        assert_eq!(a.intercept(Press,true),None);
        assert_eq!(a.intercept(Held,true),Some(false));
        a.queued(0);
        a.reset();
        assert!(a.enabled && a.pending.is_empty() && a.notice().is_none());
    }

    #[test]
    fn refusal_timeout_wrong_axis_and_late_correction(){
        let want="minecraft:oak_log[axis=x]";
        let clip=Blueprint::new([1;3],vec![want.into()],vec![1]).unwrap();
        let mut g=Guide::new(Arc::new(clip),[0;3],(-64,384)).unwrap();
        let mut a=Assist::default();
        a.queued(0);
        for tick in 0..WAIT {
            g.scan_priority(a.targets().into_iter().flatten(),0,|_,_|if tick%2==0 {Mark::Unknown}else{Mark::Missing});
            a.tick(&g);
            assert_eq!(g.total.done,0);
            assert_eq!(!a.pending.is_empty(),tick+1<WAIT);
        }
        assert_eq!(g.stock.all.iter().map(|m|m.need).sum::<usize>(),1);
        a.queued(0);
        g.scan_priority(a.targets().into_iter().flatten(),0,|_,s|compare(s,"minecraft:oak_log[axis=y]"));
        a.tick(&g);
        assert_eq!((g.total.done,g.total.wrong,a.pending.len()),(0,1,0));
        g.scan(|_,s|compare(s,want));
        assert_eq!(g.total.done,1);
        g.scan(|_,s|compare(s,"minecraft:air"));
        assert_eq!(g.total.done,0);
    }

    #[test]
    fn distant_target_updates_once_without_exceeding_guide_budget(){
        for (file,count,span) in [("prueba-23",23,[23,1,1]),("cubo-24",13_824,[24;3]),("300k",300_000,[100,30,100])] {
            let clip=if let Some(dir)=std::env::var_os("FINTERLAB_PLANS") {
                let path=std::path::PathBuf::from(dir).join(format!("FinterLab-{file}.schem"));
                crate::format::decode(&std::fs::read(path).unwrap(),false).unwrap()
            }else{Blueprint::new(span,vec!["minecraft:stone".into()],vec![1;count]).unwrap()};
            assert_eq!(clip.count,count);
            let i=clip.data.iter().rposition(|&v|v!=0).unwrap();
            let local=blueprint::local(clip.span,i);
            let mut g=Guide::new(Arc::new(clip),[0;3],(-64,384)).unwrap();
            g.change(-1);
            assert_eq!(cell(&g,local).unwrap().0,i);
            let mut a=Assist::default();
            a.queued(i);
            assert_eq!(g.total.done,0);
            let mut reads=0;
            g.scan_priority(a.targets().into_iter().flatten(),1,|p,s|{
                reads+=1;
                if reads==1 {assert_eq!(p,local);}
                compare(s,if p==local {s}else{"minecraft:air"})
            });
            a.tick(&g);
            assert!(reads<=191);
            assert_eq!((g.total.done,g.current().done,a.pending.len()),(1,1,0));
            assert_eq!(g.changed,[local]);
            assert!(cell(&g,local).is_none());
            eprintln!("{file}: {count} blocks, {reads} scan reads, 1 changed cell");
        }
    }
}
