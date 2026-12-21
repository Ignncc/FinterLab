//! FinterLab is a client-only drawing probe. Nothing here can edit a level.
mod scene;
mod render;

use std::sync::{Mutex, MutexGuard};
use mod_api::{
    ClientHost, ClientLevelUnloadEvent, Command, CommandEvent, Flow, Hooks, Identifier,
    ModelBakingCompletedEvent, MouseButtonPreEvent, RegisterClientCommandsEvent,
    RegistrationContext, RenderGuiPostEvent, StandaloneModelsEvent, SubmitCustomGeometryEvent, Text,
};
use scene::{Action, Mode, Ray, Scene, AXES, MODES};
use render::{MODELS, Palette, Report};

const HELP:&str = "/flab all · ghost · solid · box · faces · gizmo · here · status · clear";
const MIDDLE:i32=2;

#[derive(Default)]
struct State {
    palette: Palette,
    scene: Option<Scene>,
    mode: Option<Mode>,
    report: Report,
}
impl State {
    fn clear(&mut self) {
        self.mode=None;
        self.scene=None;
        self.report=Report::default();
    }

    fn command(&mut self,action:Action)->String {
        match action {
            Action::Help=>return HELP.into(),
            Action::Clear=>{self.clear();return "Vista previa eliminada.".into();}
            Action::Status=>{
                let Some(mode)=self.mode else {return "Sin vista previa. Usa /flab all.".into()};
                let mut s=format!("{} · {}",mode.label(),self.report.details());
                if let Some(scene)=self.scene {
                    let [x,y,z]=scene.min;
                    s.push_str(&format!(" · origen {x} {y} {z}"));
                }
                return s;
            }
            Action::Here=>{self.scene=None;self.mode=Some(self.mode.unwrap_or(Mode::All));}
            Action::Show(mode)=>{
                self.mode=Some(mode);
                if let Some(s)=self.scene.as_mut(){s.release();}
            }
        }
        self.report=Report::default();
        let mode=self.mode.unwrap_or(Mode::All);
        let hint=if mode.axes() {"Apunta a una flecha y arrastra con el botón central."}
                 else {"Usa /flab here para centrar o /flab clear para quitar."};
        format!("{} · {hint}",mode.label())
    }

    fn mouse(&mut self,button:i32,pressed:bool,playing:bool)->bool {
        if button!=MIDDLE || !self.mode.is_some_and(Mode::axes) {return false;}
        let Some(scene)=self.scene.as_mut() else {return false;};
        if !playing {scene.release();return false;}
        if pressed {scene.press()} else {scene.release()}
    }
}

#[derive(Default)]
struct FinterLab { inner:Mutex<State> }

impl FinterLab {
    fn state(&self)->MutexGuard<'_,State> {
        self.inner.lock().unwrap_or_else(|p|p.into_inner())
    }
}

#[mod_api::horizon_mod]
impl Hooks for FinterLab {
    fn standalone_models(&self,_:&RegistrationContext,event:&mut StandaloneModelsEvent<'_>) {
        event.models.extend(MODELS.map(str::to_owned));
    }

    fn model_baking_completed(&self,host:&mut dyn ClientHost,_:&mut ModelBakingCompletedEvent) {
        let assets=host.render_assets();
        let palette=MODELS.map(|path|{
            Identifier::parse(path).map(|id|assets.model(&id).ok()).unwrap_or(None)
        });
        self.state().palette=palette;
    }

    fn register_client_commands(&self,_:&mut dyn ClientHost,event:&mut RegisterClientCommandsEvent<'_>) {
        event.commands.push(Command::new("flab"));
        for word in MODES.iter().map(|(name,_)| *name)
            .chain(["help","clear","here","status"]) {
            event.commands.push(Command::new(&format!("flab {word}")));
        }
    }

    fn command(&self,host:&mut dyn ClientHost,event:&mut CommandEvent<'_>)->Flow {
        let Some(action)=scene::parse(event.command) else {return Flow::Continue;};
        let message=self.state().command(action);
        let mut text=Text::literal(format!("FinterLab · {message}"));
        text.style.color=Some("#C7A0FF".into());
        let _=host.chat_line(text);
        Flow::Cancel
    }

    fn client_level_unload(&self,_:&mut dyn ClientHost,_:&mut ClientLevelUnloadEvent<'_>) {
        self.state().clear();
    }

    fn mouse_button_pre(&self,host:&mut dyn ClientHost,event:&mut MouseButtonPreEvent)->Flow {
        if event.button!=MIDDLE {return Flow::Continue;}
        let playing=host.playing() && host.mouse_grabbed();
        if self.state().mouse(event.button,event.pressed,playing) {Flow::Cancel}
        else {Flow::Continue}
    }

    fn submit_custom_geometry(&self,host:&dyn ClientHost,event:&mut SubmitCustomGeometryEvent<'_>) {
        let Some(mode)=self.state().mode else {return};
        let ray=host.camera().and_then(|cam|Ray::from_view(event.view.camera,&cam.view));
        let Some(ray)=ray else {
            let mut state=self.state();
            if let Some(s)=state.scene.as_mut(){s.release();}
            state.report.no_camera=true;
            return;
        };
        let interactive=mode.axes() && host.playing() && host.mouse_grabbed();
        // No host calls while the state mutex is held.
        let (scene,palette,frames)={
            let mut state=self.state();
            let scene=state.scene.get_or_insert_with(||Scene::in_front(ray));
            if interactive {scene.track(ray);} else {scene.release();}
            (*scene,state.palette,state.report.frames)
        };
        let mut next=render::draw_scene(&mut *event.draw,&scene,mode,palette);
        next.frames=frames.saturating_add(1);
        self.state().report=next;
    }

    fn render_gui_post(&self,host:&dyn ClientHost,event:&mut RenderGuiPostEvent<'_>) {
        let (mode,scene,report)={
            let state=self.state();
            let Some(mode)=state.mode else {return};
            (mode,state.scene,state.report)
        };
        if !host.playing() {return;}
        let draw=&mut *event.draw;
        let [width,_]=draw.size();
        let mut color=0xffc9a5ff;
        let line=if report.failed() {
            color=0xffffa679;
            "FinterLab  ·  Revisa /flab status".to_owned()
        } else if let Some(scene)=scene {
            let [w,h,d]=scene.size();
            let suffix=if let Some(axis)=scene.axis() {
                color=render::AXIS_COLORS[axis];
                if scene.dragging() {
                    format!("{}  {}  ·  Suelta para fijar",AXES[axis],scene.min[axis])
                } else {format!("{}  ·  Arrastra con botón central",AXES[axis])}
            } else if mode.models() {
                format!("{}  ·  {}/{} bloques",mode.label(),report.copies,scene::COUNT)
            } else {mode.label().to_string()};
            format!("FinterLab  ·  {w}×{h}×{d}  ·  {suffix}")
        } else {"FinterLab  ·  Esperando vista  ·  /flab status".to_owned()};
        let line=if draw.text_width(&line)+16.0>width {
            if report.failed() {"FinterLab · /flab status".to_string()}
            else {format!("FinterLab · {}",mode.label())}
        } else {line};
        let w=draw.text_width(&line)+14.0;
        let x=((width-w)*0.5).floor().max(0.0);
        draw.fill([x,6.0,w,17.0],0xde171526);
        draw.fill([x,6.0,2.0,17.0],color);
        draw.text(&line,[x+7.0,11.0],color,true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simple_mode_changes_keep_anchor_and_here_reanchors() {
        let mut state=State::default();
        state.command(Action::Show(Mode::Ghost));
        let s=Scene::in_front(Ray::new([10.,10.,10.],[0.,0.,1.]).unwrap());
        state.scene=Some(s);
        state.command(Action::Show(Mode::Solid));
        assert_eq!(state.scene.unwrap().min,s.min);
        state.command(Action::Here);
        assert!(state.scene.is_none());
        assert_eq!(state.mode,Some(Mode::Solid));
        state.command(Action::Clear);
        assert!(state.mode.is_none() && state.scene.is_none());
    }
    #[test]
    fn mouse_capture_is_exclusive_to_targeted_middle_drag() {
        let mut state=State::default();
        let mut scene=Scene::in_front(Ray::new([0.,2.,0.],[0.,0.,-1.]).unwrap());
        let pivot=scene.pivot();
        let origin=scene::shift(pivot,2,9.);
        scene.track(Ray::new(origin,[2.,0.,-9.]).unwrap());
        state.scene=Some(scene);
        state.mode=Some(Mode::Ghost);
        assert!(!state.mouse(MIDDLE,true,true));
        state.mode=Some(Mode::Gizmo);
        for button in [0,1,3] {assert!(!state.mouse(button,true,true));}
        assert!(state.mouse(MIDDLE,true,true));
        assert!(state.scene.unwrap().dragging());
        assert!(state.mouse(MIDDLE,false,true));
        assert!(!state.mouse(MIDDLE,true,true));
        assert!(!state.mouse(MIDDLE,true,false));
        assert!(!state.scene.unwrap().dragging());
    }
}
