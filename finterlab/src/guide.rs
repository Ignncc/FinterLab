//! Client adapter for the survival planner. Reads loaded blocks and the local
//! inventory only. This module never constructs or submits a server operation.
use crate::{FinterLab,State,clipboard,scene::{Mode,Operation},survival::{self,Guide,Inventory,Mark}};
use mod_api::{ClientHost,GameMode,DrawContext};
use std::{collections::HashMap,sync::Arc};

pub fn mode(host:&dyn ClientHost)->Option<GameMode>{
    host.local_player()?.game_mode(host)
}

pub fn inventory(host:&dyn ClientHost)->Option<Inventory> {
    let stacks=host.local_player()?.inventory(host)?;
    let mut result=Inventory::new();
    for stack in stacks {
        let id=stack.item().id(host).to_string();
        *result.entry(id).or_default()+=stack.count() as usize;
    }
    Some(result)
}

impl State {
    pub fn set_survival(&mut self,enabled:bool) {
        if self.survival==enabled {return;}
        self.survival=enabled;
        self.keys.suspend();
        // Never let Enter on a pinned guide become a real placement on a
        // mode change. The clipboard remains available through /flab paste.
        if self.guide.is_some() {self.clear();}else{self.invalidate();}
    }

    pub fn navigate(&mut self,dir:i32)->Result<String,String>{
        self.guide.as_mut().ok_or("Fija primero la guía con Enter en supervivencia.")?.navigate(dir)
    }
    pub fn layer(&mut self,dir:i32)->Result<String,String> {
        let guide=self.guide.as_mut().ok_or("Fija primero la guía con Enter en supervivencia.")?;
        guide.change(dir);
        let label=guide.layer_name();
        self.preview=None;
        self.serial=self.serial.wrapping_add(1);
        Ok(format!("Guía · {label}"))
    }
}

impl FinterLab {
    pub fn start_guide(&self,host:&dyn ClientHost,op:Operation)->Result<(),String>{
        if !matches!(op,Operation::Place|Operation::Check) {
            return Err("En supervivencia construyes a mano. El historial es de creativo.".into());
        }
        if mode(host)!=Some(GameMode::Survival) ||
            !host.client_session().client_server().is_some_and(|s|s.integrated_local) {
            return Err("Abre un mundo local en supervivencia para usar la guía.".into());
        }
        let (source,pose,serial)={
            let mut st=self.state();
            st.set_survival(true);
            if st.guide.is_some() {
                if op==Operation::Place {st.layer(1)?;}
                return Ok(());
            }
            let pose=st.scene.filter(|s|!s.dragging() && st.mode.is_some_and(Mode::models))
                .and_then(|s|s.pose()).ok_or("Muestra el plano con F8 y suelta los controles.")?;
            (st.active().cloned(),pose,st.serial)
        };
        let height=host.client_session().client_level().and_then(|l|l.height(host))
            .ok_or("No se pudo leer la altura de la dimensión.")?;
        let clip=match source {
            Some(c)=>clipboard::oriented(host,&c,pose)?,
            None=>survival::arch(pose)?,
        };
        let guide=Guide::new(Arc::new(clip),pose.min,height)?;
        let mut st=self.state();
        if st.serial!=serial {return Err("La vista cambió. Inténtalo otra vez.".into());}
        st.invalidate();
        st.preview=None;
        st.report=Default::default();
        st.mode=Some(Mode::Ghost);
        st.guide=Some(guide);
        Ok(())
    }

    pub fn tick_guide(&self,host:&dyn ClientHost) {
        let current=mode(host);
        let (mut guide,serial)={
            let mut st=self.state();
            if let Some(current)=current {st.set_survival(current==GameMode::Survival);}
            if current!=Some(GameMode::Survival){return;}
            let Some(guide)=st.guide.take() else {return};
            (guide,st.serial)
        };
        if let Some(level)=host.client_session().client_level() {
            let mut cache=HashMap::new();
            let mut chunks=HashMap::new();
            let mut conflicts=Vec::new();
            guide.scan(|pos,expected|{
                let chunk=(pos[0].div_euclid(16),pos[2].div_euclid(16));
                if !*chunks.entry(chunk).or_insert_with(||level.is_loaded(host,pos)) {return Mark::Unknown;}
                let Some(state)=level.block_state(host,pos) else {return Mark::Unknown;};
                let name=cache.entry(state).or_insert_with(||host.block_state_string(state));
                let mark=name.as_deref().map_or(Mark::Unknown,|actual|survival::compare(expected,actual));
                if matches!(mark,Mark::Wrong|Mark::Reorient){conflicts.push((pos,state));}
                mark
            });
            if let Some(pos)=guide.hint_position() {
                if let Some((_,state))=conflicts.iter().find(|(at,_)|*at==pos) {
                    if let Some(Some(name))=cache.get(state){guide.record_found(name);}
                }
            }
        }
        let mut st=self.state();
        if st.serial==serial {st.guide=Some(guide);}
    }
}

pub struct Hud {
    title:String, short:String, detail:String, progress:f32, alert:bool,
}
impl Hud {
    pub fn new(g:&Guide,report:crate::render::Report)->Self {
        let p=g.current();
        let t=g.total;
        let label=g.layer_name();
        let outside=g.view.clip.count-t.total;
        let warning=if report.failed() {" · Error de vista".to_string()}
            else if report.sampled>0 {" · Vista parcial".to_string()}
            else if p.wrong>0 {format!(" · {} en rojo",p.wrong)}
            else if p.unknown>0 {format!(" · {} por revisar",p.unknown)}
            else if outside>0 {format!(" · {outside} fuera")}else{String::new()};
        let short=format!("{label} · {}/{}{warning}",p.done,p.total);
        let title=format!("Guía · {short}   |   Plano {}/{}",t.done,t.total);
        Self{title,short,detail:g.hint(),progress:p.done as f32/p.total as f32,alert:p.wrong>0}
    }
    pub fn draw(self,d:&mut dyn DrawContext,width:f32) {
        let header=if d.text_width(&self.title)+20.<=width {self.title}else{self.short};
        let keys="Re / Av Pág · Capas    F8 · Materiales    V · Mover";
        let w=(d.text_width(&header).max(d.text_width(&self.detail)).max(d.text_width(keys))+18.)
            .min(width-6.).max(8.);
        let x=((width-w)*0.5).floor();
        let color=if self.alert {0xffff848d}else{0xff83e1c7};
        d.fill([x,6.,w,42.],0xde151528);
        d.fill([x,6.,2.,42.],color);
        for (i,(mut s,tint)) in [(header,0xffd8bfff),(self.detail,color),(keys.to_owned(),0xffbdc1db)].into_iter().enumerate() {
            while !s.is_empty() && d.text_width(&s)+12.>w {s.pop();}
            d.text(&s,[x+7.,10.+12.*i as f32],tint,true);
        }
        d.fill([x,47.,w,2.],0xff40365a);
        if self.progress>0. {d.fill([x,47.,w*self.progress,2.],color);}
    }
}
