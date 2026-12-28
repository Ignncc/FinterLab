//! One voluntary use on an existing support. Never fabricate a hit in empty air.
use crate::{FinterLab, Language, blueprint, guide, scene::Pos, survival::{Guide, Mark, prop}};
use mod_api::{ClientHost, CrosshairTarget, GameMode, HostBlockStates, InteractionAttempt};
use std::sync::Arc;

pub const KEY:&str="smart_placement";
const WAIT:u8=40;

#[derive(Default)]
pub struct Assist {
    pub enabled:bool,
    pub spent:bool,
    claimed:bool,
    pending:Option<(usize,u8)>,
    message:Option<(Arc<str>,u8)>,
}

impl Assist {
    // None means inspect a new press. Held use may only follow vanilla presses.
    fn intercept(&mut self,attempt:InteractionAttempt,armed:bool)->Option<bool>{
        if !self.enabled {return Some(false);}
        if attempt==InteractionAttempt::Held {return Some(self.claimed);}
        self.claimed=false;
        (attempt!=InteractionAttempt::Press || !armed).then_some(false)
    }
    pub fn reset(&mut self) {
        *self=Self{enabled:self.enabled,..Self::default()};
    }
    pub fn target(&self)->Option<usize>{self.pending.map(|v|v.0)}
    pub fn notice(&self)->Option<Arc<str>>{self.message.as_ref().map(|v|v.0.clone())}
    fn show(&mut self,text:impl Into<Arc<str>>) {self.message=Some((text.into(),WAIT));}
    fn queued(&mut self,index:usize,lang:Language) {
        self.pending=Some((index,WAIT));
        self.show(lang.text("Esperando al servidor…","Waiting for server…"));
    }
    // send_use_item_on does not predict a placement. Only the ordinary guide
    // scan of the synchronized level can update counts or retire geometry.
    pub fn tick(&mut self,guide:&Guide,lang:Language) {
        if let Some((_,ttl))=&mut self.message {
            *ttl-=1;
            if *ttl==0 {self.message=None;}
        }
        let Some((i,left))=self.pending else{return};
        self.pending=None;
        match guide.view.marks[i] {
            Mark::Missing|Mark::Unknown if left>1=>self.pending=Some((i,left-1)),
            Mark::Missing|Mark::Unknown=>self.show(lang.text("Sin confirmar · Sigue pendiente","Unconfirmed · Still pending")),
            Mark::Done=>self.show(lang.text("Bloque verificado","Block verified")),
            _=>self.show(lang.text("Revisa el bloque y su orientación","Check block and orientation")),
        }
    }
}

// The ordinary game ray must actually cross the shared face of the two cells.
const FACES:[Pos;6]=[[0,-1,0],[0,1,0],[0,0,-1],[0,0,1],[-1,0,0],[1,0,0]];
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

fn cell(guide:&Guide,at:Pos)->Option<(usize,&str)> {
    let clip=&guide.view.clip;
    let mut local=[0;3];
    for a in 0..3 {
        local[a]=at[a].checked_sub(guide.min[a])?;
        if !(0..clip.span[a]).contains(&local[a]) {return None;}
    }
    let i=blueprint::index(clip.span,local);
    if !guide.view.range().contains(&i) || !matches!(guide.view.marks[i],Mark::Missing|Mark::Unknown) {return None;}
    Some((i,&clip.palette[usize::from(clip.data[i].checked_sub(1)?)]))
}

#[derive(Debug,PartialEq)]
enum Material { Bar(u8), Pack, Missing }
fn locate(selected:u8,mut matches:impl FnMut(usize)->bool)->Material {
    if selected<9 && matches(selected as usize){return Material::Bar(selected);}
    match (0..36).find(|&i|matches(i)) {
        Some(i) if i<9=>Material::Bar(i as u8),
        Some(_)=>Material::Pack,
        None=>Material::Missing,
    }
}

fn place(host:&mut dyn ClientHost,expected:&str,support:Pos,face:u8,lang:Language)->Result<(),String> {
    let manual=lang.text("Usa colocación manual para este bloque","Place this block manually");
    if prop(expected,"half")==Some("upper") || prop(expected,"part")==Some("head") {return Err(manual.into());}
    let block=host.block_state_id(expected).ok_or(manual)?.block();
    let item=host.block_item(block).ok_or(manual)?;
    // Exclude ambiguous mappings (wall variants), fluids and non-block items.
    if host.item_block(item)!=Some(block) {return Err(manual.into());}
    let unavailable=lang.text("No se pudo seleccionar el material","Could not select material");
    let selected=host.local_selected_slot().filter(|s|*s<9).ok_or(unavailable)?;
    let slots=host.local_inventory().filter(|v|v.len()==36).ok_or(unavailable)?;
    let slot=match locate(selected,|i|slots[i].as_ref().is_some_and(|s|s.count()>0 && s.item()==item)) {
        Material::Bar(slot)=>slot,
        other=>{
            let msg=if other==Material::Pack {lang.text("Pasa a la barra","Move to hotbar")}
                else {lang.text("Falta","Missing")};
            return Err(format!("{msg} · {}",item.id(host)));
        }
    };
    if slot!=selected {
        host.select_hotbar_slot(slot).map_err(|_|unavailable)?;
        if host.local_selected_slot()!=Some(slot){return Err(unavailable.into());}
    }
    if !host.send_use_item_on(support,face,false) {
        return Err(lang.text("Uso no enviado · Sigue pendiente","Use not sent · Still pending").into());
    }
    Ok(())
}

impl FinterLab {
    pub fn read_smart(&self,host:&dyn ClientHost)->bool {
        let enabled=host.setting_bool(KEY).unwrap_or(false);
        let mut st=self.state();
        st.smart.enabled=enabled;
        if !enabled {st.smart.reset();}
        enabled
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
        if !host.playing() || !host.window_focused() || !host.mouse_grabbed() || host.mod_screen().is_some()
            || guide::mode(host)!=Some(GameMode::Survival)
            || !host.client_session().client_server().is_some_and(|s|s.integrated_local) {return false;}
        let Some(CrosshairTarget::Block{pos,state,hit})=host.crosshair_target() else{return false};
        let support=[pos.x,pos.y,pos.z];
        let Some((at,face))=adjacent(support,hit) else{return false};
        if host.block_states().replaceable(state)!=Some(false) ||
            host.block_states().has_block_entity(state)!=Some(false) {return false;}
        let (index,expected,serial,lang)={
            let mut st=self.state();
            let Some((i,name))=st.guide.as_ref().and_then(|g|cell(g,at)) else{return false};
            if st.smart.spent || st.smart.pending.is_some() {
                st.smart.claimed=true;
                return true;
            }
            let name=name.to_owned();
            st.smart.spent=true;
            st.smart.claimed=true;
            (i,name,st.serial,st.lang)
        };
        let air=host.client_session().client_level().filter(|l|l.is_loaded(host,at))
            .and_then(|l|l.block_state(host,at)).and_then(|s|host.block_states().is_air(s));
        if air!=Some(true) {
            let mut st=self.state();
            st.smart.claimed=false;
            return false;
        }
        let result=place(host,&expected,support,face,lang);
        let mut st=self.state();
        if st.serial==serial && st.smart.enabled {
            match result {
                Ok(())=>st.smart.queued(index,lang),
                Err(reason)=>st.smart.show(reason),
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{blueprint::Blueprint,survival::compare};
    use mod_api::BlockHit;
    const LANG:Language=Language::English;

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
    fn prefer_held_then_hotbar_never_move_backpack_stacks(){
        assert_eq!(locate(8,|i|[0,8,9].contains(&i)),Material::Bar(8));
        assert_eq!(locate(3,|i|[8,9].contains(&i)),Material::Bar(8));
        assert_eq!(locate(0,|i|i==35),Material::Pack);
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
        a.queued(0,LANG);
        a.reset();
        assert!(a.enabled && a.target().is_none() && a.notice().is_none());
    }

    #[test]
    fn refusal_timeout_wrong_axis_and_late_correction(){
        let want="minecraft:oak_log[axis=x]";
        let clip=Blueprint::new([1;3],vec![want.into()],vec![1]).unwrap();
        let mut g=Guide::new(Arc::new(clip),[0;3],(-64,384)).unwrap();
        let mut a=Assist::default();
        a.queued(0,LANG);
        for tick in 0..WAIT {
            g.scan_priority(a.target(),false,|_,_|if tick%2==0 {Mark::Unknown}else{Mark::Missing});
            a.tick(&g,LANG);
            assert_eq!(g.total.done,0);
            assert_eq!(a.target().is_some(),tick+1<WAIT);
        }
        assert_eq!(g.materials(None)[0].need,1);
        a.queued(0,LANG);
        g.scan_priority(a.target(),false,|_,s|compare(s,"minecraft:oak_log[axis=y]"));
        a.tick(&g,LANG);
        assert_eq!((g.total.done,g.total.wrong,a.target()),(0,1,None));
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
            a.queued(i,LANG);
            assert_eq!(g.total.done,0);
            let mut reads=0;
            g.scan_priority(a.target(),true,|p,s|{
                reads+=1;
                if reads==1 {assert_eq!(p,local);}
                compare(s,if p==local {s}else{"minecraft:air"})
            });
            a.tick(&g,LANG);
            assert!(reads<=191);
            assert_eq!((g.total.done,g.current().done,a.target()),(1,1,None));
            assert_eq!(g.changed,[local]);
            assert!(cell(&g,local).is_none());
            eprintln!("{file}: {count} blocks, {reads} scan reads, 1 changed cell");
        }
    }
}
