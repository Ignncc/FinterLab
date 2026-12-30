//! Client adapter for the survival planner. Reads loaded blocks and the local
//! inventory only. This module never constructs or submits a server operation.
use crate::{FinterLab,State,clipboard,scene::{Mode,Operation},survival::{self,Guide,Mark}};
use mod_api::{ClientHost,GameMode,DrawContext};
use std::{borrow::Cow,collections::HashMap,sync::Arc};
use crate::lang::Language;

pub fn mode(host:&dyn ClientHost)->Option<GameMode>{
    host.local_player()?.game_mode(host)
}

impl State {
    fn pinned(&mut self)->Result<&mut Guide,String>{
        self.guide.as_mut().ok_or_else(||self.lang.text("Fija primero la guía en supervivencia.",
            "Pin a guide in survival first.").into())
    }
    pub fn set_survival(&mut self,enabled:bool) {
        if self.survival==enabled {return;}
        self.survival=enabled;
        self.keys.suspend();
        if self.build.is_some(){return;}
        // Never let Enter on a pinned guide become a real placement on a
        // mode change. The clipboard remains available through /flab paste.
        if self.guide.is_some() {self.clear();}else{self.invalidate();}
    }

    pub fn navigate(&mut self,dir:i32)->Result<String,String>{
        let lang=self.lang;
        self.pinned()?.navigate(dir,lang)
    }
    pub fn layer(&mut self,dir:i32)->Result<String,String> {
        let lang=self.lang;
        let guide=self.pinned()?;
        guide.change(dir);
        let label=guide.layer_name(lang);
        self.smart.changed_layer();
        self.serial=self.serial.wrapping_add(1);
        Ok(format!("{} · {label}",lang.text("Guía","Guide")))
    }
}

impl FinterLab {
    pub fn start_guide(&self,host:&dyn ClientHost,op:Operation)->Result<(),String>{
        let lang=self.state().lang;
        if !matches!(op,Operation::Place|Operation::Check) {
            return Err(lang.text("En supervivencia construyes a mano. El historial es de creativo.",
                "Build by hand in survival. History is only available in creative.").into());
        }
        if mode(host)!=Some(GameMode::Survival) ||
            !host.client_session().client_server().is_some_and(|s|s.integrated_local) {
            return Err(lang.text("Abre un mundo local en supervivencia para usar la guía.","Open a local survival world to use the guide.").into());
        }
        let (source,pose,serial)={
            let mut st=self.state();
            st.set_survival(true);
            if st.guide.is_some() {
                if op==Operation::Place {st.layer(1)?;}
                return Ok(());
            }
            let pose=st.scene.filter(|s|!s.dragging() && st.mode.is_some_and(Mode::models))
                .and_then(|s|s.pose()).ok_or(lang.text("Muestra el plano con F8 y suelta los controles.","Show the plan with F8 and release the controls."))?;
            (st.active().cloned(),pose,st.serial)
        };
        let height=host.client_session().client_level().and_then(|l|l.height(host))
            .ok_or(lang.text("No se pudo leer la altura de la dimensión.","Could not read dimension height."))?;
        let clip=match source {
            Some(c)=>clipboard::oriented(host,&c,pose)?,
            None=>survival::arch(pose)?,
        };
        let guide=Guide::new(Arc::new(clip),pose.min,height)?;
        let mut st=self.state();
        if st.serial!=serial {return Err(lang.text("La vista cambió. Inténtalo otra vez.","The view changed. Try again.").into());}
        st.invalidate();
        st.preview=None;
        st.report=Default::default();
        st.mode=Some(Mode::Ghost);
        st.guide=Some(guide);
        Ok(())
    }

    pub fn tick_guide(&self,host:&dyn ClientHost) {
        let current=mode(host);
        let (mut guide,serial,target,spent,options)={
            let mut st=self.state();
            if let Some(current)=current {st.set_survival(current==GameMode::Survival);}
            if current!=Some(GameMode::Survival){return;}
            let Some(guide)=st.guide.take() else {return};
            (guide,st.serial,st.smart.targets(),std::mem::take(&mut st.smart.spent),st.rendering.outline)
        };
        let before=guide.current();
        if let Some(level)=host.client_session().client_level() {
            let mut cache=HashMap::new();
            let mut chunks=HashMap::new();
            let mut conflicts=Vec::new();
            let read=|pos:crate::Pos,expected:&str|{
                let chunk=(pos[0].div_euclid(16),pos[2].div_euclid(16));
                if !*chunks.entry(chunk).or_insert_with(||level.is_loaded(host,pos)) {return Mark::Unknown;}
                let Some(state)=level.block_state(host,pos) else {return Mark::Unknown;};
                let name=cache.entry(state).or_insert_with(||host.block_state_string(state));
                let mark=name.as_deref().map_or(Mark::Unknown,|actual|survival::compare(expected,actual));
                if matches!(mark,Mark::Wrong|Mark::Reorient){conflicts.push((pos,state));}
                mark
            };
            let aim=if options.mode(true).outlines() {
                crate::smart::outline_targets(host,&guide)
            }else{[None;2]};
            let previous=std::mem::replace(&mut guide.last_hit,aim[1]);
            guide.pointed=None;
            if target[0].is_some() || spent>0 || aim!=[None;2] || previous.is_some() {
                let manual=aim.into_iter().chain([previous.filter(|i|!aim.contains(&Some(*i)))])
                    .flatten().filter(|i|!target.contains(&Some(*i)));
                guide.scan_priority(target.into_iter().flatten().chain(manual),spent,read);
            }
            else {guide.scan(read);}
            if options.focus {
                guide.pointed=aim.into_iter().flatten().find(|&i|{
                    let m=guide.view.marks[i];
                    m.conflict() || (!options.errors && m!=Mark::Done)
                });
            }
            if let Some(pos)=guide.hint_position() {
                if let Some((_,state))=conflicts.iter().find(|(at,_)|*at==pos) {
                    if let Some(Some(name))=cache.get(state){guide.record_found(name);}
                }
            }
        }
        let mut st=self.state();
        if st.serial==serial {
            st.smart.tick(&guide);
            if let Some(preview)=&mut st.preview {preview.patch(&guide.view,&guide.changed);}
            let advance=options.advance && guide.completed_layer(before);
            st.guide=Some(guide);
            if advance {let _=st.layer(1);}
        }
    }
}

pub struct Hud {
    title:String, detail:String, progress:f32, alert:bool, positioned:bool,
    keys:Option<Arc<crate::shortcuts::Hints>>,
}

// Preserve the complete location when shortening an instruction. Binary
// search bounds the number of host measurements even for long block IDs.
pub(crate) fn fit(text:&str,positioned:bool,limit:f32,mut width:impl FnMut(&str)->f32)->Cow<'_,str> {
    if width(text)<=limit {return Cow::Borrowed(text);}
    let (body,suffix)=if positioned {
        if let Some((body,pos))=text.rsplit_once(" · ") {
            if width(pos)>limit {return Cow::Borrowed("");}
            let suffix=&text[body.len()..];
            if width(&format!("…{suffix}"))>limit {return Cow::Borrowed(pos);}
            (body,suffix)
        }else{(text,"")}
    }else{(text,"")};
    if width("…")>limit {return Cow::Borrowed("");}
    let (mut lo,mut hi)=(0,body.len());
    let mut candidate=String::with_capacity(text.len()+3);
    while lo<hi {
        let mid=body.ceil_char_boundary((lo+hi).div_ceil(2));
        candidate.clear();
        candidate.push_str(&body[..mid]);
        candidate.push('…');
        candidate.push_str(suffix);
        if width(&candidate)<=limit {lo=mid;}
        else {hi=body.floor_char_boundary(mid-1);}
    }
    candidate.truncate(lo);
    candidate.push('…');
    candidate.push_str(suffix);
    Cow::Owned(candidate)
}

impl Hud {
    pub fn new(g:&Guide,report:crate::render::Report,lang:Language,keys:Option<Arc<crate::shortcuts::Hints>>,
               smart:&crate::smart::Assist,prefs:crate::interface::Preferences,scene:Option<crate::scene::Scene>)->Self {
        let p=g.current();
        let t=g.total;
        let label=g.layer_name(lang);
        let outside=g.view.clip.count-t.total;
        let mut warning=if report.failed() {lang.text(" · Error de vista"," · Preview error").to_string()}
            else if p.wrong==1 {" · 1 error".to_string()}
            else if p.wrong>0 {format!(" · {} {}",p.wrong,lang.text("errores","errors"))}
            else if p.unknown>0 {format!(" · {} {}",p.unknown,lang.text("por revisar","unchecked"))}
            else if outside>0 {format!(" · {outside} {}",lang.text("fuera","outside"))}else{String::new()};
        if report.sampled>0 || report.outlines_partial {warning.push_str(lang.text(" · Vista parcial"," · Partial preview"));}
        if report.pending>0 {warning.push_str(lang.text(" · Preparando"," · Preparing"));}
        let [x,y,z]=g.view.clip.span;
        let mut fields=vec![if smart.enabled {"Smart".into()}else{lang.text("Guía","Guide").into()}];
        if prefs.show[2]{fields.push(label);}
        if prefs.show[4]{fields.push(format!("{}/{}",p.done,p.total));}
        if prefs.show[0]{fields.push(format!("{x}×{y}×{z}"));}
        if prefs.show[1] && let Some(s)=scene {fields.push(s.orientation(lang));}
        if prefs.show[3] {
            fields.push(format!("{} {}",t.total,lang.text("bloques","blocks")));
            if !prefs.compact {fields.push(format!("{} {}",p.total.saturating_sub(p.done+p.wrong+p.unknown),lang.text("faltan","missing")));}
        }
        let mut title=fields.join(" · ");
        if prefs.show[6] || report.failed() {title.push_str(&warning);}
        let notice=smart.notice();
        let positioned=notice.is_some() || g.hint_position().is_some();
        let detail=if !prefs.show[6] {String::new()}else if let Some(s)=notice {s.to_string()}
            else if positioned || !prefs.compact {g.hint(lang)}else{String::new()};
        Self{title,detail,progress:p.done as f32/p.total.max(1) as f32,
            alert:p.wrong>0 || report.failed(),keys,positioned}
    }
    pub fn draw(self,d:&mut dyn DrawContext,prefs:crate::interface::Preferences) {
        use crate::panel::*;
        let color=if self.alert {RED}else{PAPER};
        let limit=(d.size()[0]-8.)*100./prefs.hud as f32-16.;
        let title=if self.detail.is_empty(){self.title}else{
            let text=format!("{} · {}",self.title,self.detail);
            fit(&text,self.positioned,limit,|s|d.text_width(s)).into_owned()
        };
        prefs.draw(d,&[(&title,color)],Some(self.progress),self.keys.as_deref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn narrow_hud_keeps_whole_coordinates_and_multibyte_text() {
        let pos="-123456 64 -987654";
        let text=format!("Añade vela ×2 · {pos}");
        for limit in 0..48 {
            let fitted=fit(&text,true,limit as f32,|s|s.chars().count() as f32);
            assert!(fitted.chars().count()<=limit);
            if limit>=pos.len(){assert!(fitted.ends_with(pos));}else{assert!(fitted.is_empty());}
            if limit>=text.chars().count(){assert_eq!(fitted,text);}
        }
    }
}
