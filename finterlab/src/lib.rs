//! Integrated-world placement probe with a purely visual client preview.
mod bridge;
mod gizmo;
mod placement;
mod scene;
mod render;

use std::sync::{Arc, Mutex, MutexGuard};
use mod_api::{
    ClientHost, ClientLevelUnloadEvent, Command, CommandEvent, Flow, Hooks, Identifier,
    ModelBakingCompletedEvent, MouseButtonPreEvent, RegisterClientCommandsEvent,
    PlayerLoggedOutEvent, Registrar, RegistrationContext, ServerHost, RenderGuiPostEvent, StandaloneModelsEvent, SubmitCustomGeometryEvent, Text,
};
use scene::{Action, Mode, Ray, Scene, AXES, MODES, CONTROLS, Operation, Pos};
use render::{MODELS, Palette, Report};

const HELP:&str = "/flab all · ghost · solid · box · faces · gizmo · here · status · clear\n/flab rings [x|y|z|off] · rotate [x|y|z] 90|180|270 · flip x|z\n/flab move up|down|east|west|north|south\n/flab check · place (coloca bloques reales) · undo · redo";

fn line(message:String)->Text {
    let mut text=Text::literal(format!("FinterLab · {message}"));
    text.style.color=Some("#C7A0FF".into());
    text
}
const MIDDLE:i32=2;

#[derive(Default)]
struct State {
    palette: Palette,
    scene: Option<Scene>,
    mode: Option<Mode>,
    report: Report,
    blocked: Option<Pos>,
    serial: i64,
}
impl State {
    fn invalidate(&mut self) {
        self.blocked=None;
        self.serial=self.serial.wrapping_add(1);
    }
    fn clear(&mut self) {
        self.invalidate();
        self.mode=None;
        self.scene=None;
        self.report=Report::default();
    }

    fn prepare(&mut self,op:Operation)->Result<(Option<scene::Pose>,i64),String> {
        let pose=if matches!(op,Operation::Place|Operation::Check) {
            let valid=self.mode.is_some_and(Mode::models) && self.report.copies==scene::COUNT
                && !self.report.no_camera && self.report.frames>0;
            let snapshot=self.scene.filter(|s|valid && !s.dragging()).and_then(|s|s.pose())
                .ok_or("Usa /flab all y suelta el arco cuando veas los 15 bloques.")?;
            Some(snapshot)
        } else {None};
        self.invalidate();
        Ok((pose,self.serial))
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
                    s.push_str(&format!(" · origen {x} {y} {z} · {}",scene.orientation()));
                    if let Some([a,b,c])=self.blocked {s.push_str(&format!(" · obstáculo {a} {b} {c}"));}
                }
                return s;
            }
            Action::Request(_)=>return HELP.into(),
            Action::Rotate(_)|Action::Turn(_,_)|Action::Flip(_)|Action::Move(_,_)=>{
                let Some(scene)=self.scene.as_mut() else {return "Primero usa /flab all.".into();};
                scene.transform(action);
                let [x,y,z]=scene.min;
                let orientation=scene.orientation();
                self.invalidate();
                self.report=Report::default();
                return format!("{orientation} · origen {x} {y} {z} · /flab check");
            }
            Action::Here=>{self.scene=None;self.mode=Some(self.mode.unwrap_or(Mode::All));}
            Action::Show(mode)=>{
                self.mode=Some(mode);
                if let Some(s)=self.scene.as_mut(){s.release();}
            }
        }
        self.invalidate();
        self.report=Report::default();
        let mode=self.mode.unwrap_or(Mode::All);
        let hint=if matches!(mode,Mode::Rings(_)) {
            "Botón central sobre el aro para girar 90° o arrastrar. /flab all vuelve a las flechas."
        } else if mode.models() {"Gira con /flab rings · /flab check · /flab place coloca bloques reales."}
                 else if mode.axes() {"Apunta a una flecha y arrastra con el botón central."}
                 else {"Usa /flab here para centrar o /flab clear para quitar."};
        format!("{} · {hint}",mode.label())
    }

    fn mouse(&mut self,button:i32,pressed:bool,playing:bool)->bool {
        if button!=MIDDLE || !self.mode.is_some_and(Mode::axes) {return false;}
        let Some(scene)=self.scene.as_mut() else {return false;};
        if !playing {scene.release();return false;}
        if pressed {return scene.press();}
        let before=scene.pose();
        let used=scene.finish();
        if before!=scene.pose() {
            self.invalidate();
            self.report=Report::default();
        }
        used
    }
}

#[derive(Default)]
struct FinterLab { inner:Arc<Mutex<State>> }

impl FinterLab {
    fn state(&self)->MutexGuard<'_,State> {
        self.inner.lock().unwrap_or_else(|p|p.into_inner())
    }
}

#[mod_api::horizon_mod]
impl Hooks for FinterLab {
    fn register(&self,r:&mut dyn Registrar,_:&RegistrationContext) {
        bridge::register(r,self.inner.clone());
    }

    fn player_logged_out(&self,_:&mut dyn ServerHost,event:&mut PlayerLoggedOutEvent<'_>) {
        bridge::logout(event.player);
    }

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
            .chain(CONTROLS.iter().map(|(name,_)|*name)) {
            event.commands.push(Command::new(&format!("flab {word}")));
        }
    }

    fn command(&self,host:&mut dyn ClientHost,event:&mut CommandEvent<'_>)->Flow {
        let Some(action)=scene::parse(event.command) else {return Flow::Continue;};
        let message=if let Action::Request(op)=action {
            let prepared=self.state().prepare(op);
            match prepared.and_then(|(pose,id)|bridge::request(host,op,pose,id)) {
                Ok(())=>return Flow::Cancel,
                Err(e)=>e,
            }
        } else {self.state().command(action)};
        let _=host.chat_line(line(message));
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
        let (scene,palette,frames,blocked)={
            let mut state=self.state();
            let scene=state.scene.get_or_insert_with(||Scene::in_front(ray));
            let before=scene.pose();
            if !interactive {scene.release();}
            else if let Mode::Rings(only)=mode {scene.track_rings(ray,only);}
            else {scene.track(ray);}
            let snapshot=*scene;
            if before!=snapshot.pose() {state.invalidate();}
            (snapshot,state.palette,state.report.frames,state.blocked)
        };
        let mut next=render::draw_scene(&mut *event.draw,&scene,mode,palette,blocked,ray.eye);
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
            let suffix=if let Mode::Rings(only)=mode {
                if let Some(spin)=scene.spin {
                    color=0xffffd56a;
                    if spin.moved {
                        format!("{}  {:+}°  ·  Suelta para fijar",AXES[spin.hit.axis],(spin.steps%4)*90)
                    } else {format!("{}  ·  Suelta para girar 90°",AXES[spin.hit.axis])}
                } else if let Some(axis)=scene.axis() {
                    color=0xffffd56a;
                    format!("{}  ·  Clic central o arrastra",AXES[axis])
                } else if let Some(axis)=only {
                    color=render::AXIS_COLORS[axis];
                    format!("Anillo {}  ·  Apunta al aro",AXES[axis])
                } else {"Anillos  ·  Apunta a un aro".to_string()}
            } else if let Some(axis)=scene.axis() {
                color=render::AXIS_COLORS[axis];
                if scene.dragging() {
                    format!("{}  {}  ·  Suelta para fijar",AXES[axis],scene.min[axis])
                } else {format!("{}  ·  Arrastra con botón central",AXES[axis])}
            } else if mode.models() {
                format!("{}  ·  {}/{} bloques",mode.label(),report.copies,scene::COUNT)
            } else {mode.label().to_string()};
            format!("FinterLab  ·  {w}×{h}×{d}  ·  {}  ·  {suffix}",scene.orientation())
        } else {"FinterLab  ·  Esperando vista  ·  /flab status".to_owned()};
        let line=if draw.text_width(&line)+16.0>width {
            if report.failed() {"FinterLab · /flab status".to_string()}
            else if let Some(spin)=scene.and_then(|s|s.spin) {
                format!("{}  {:+}°",AXES[spin.hit.axis],if spin.moved {(spin.steps%4)*90} else {90})
            } else {format!("FinterLab · {}",mode.label())}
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

    #[test]
    fn placement_requires_a_complete_visible_snapshot_but_undo_does_not() {
        let mut state=State::default();
        assert!(state.prepare(Operation::Undo).is_ok());
        assert!(state.prepare(Operation::Place).is_err());
        state.command(Action::Show(Mode::Box));
        let s=Scene::in_front(Ray::new([25.,-58.4,7.],[0.,0.,1.]).unwrap());
        state.scene=Some(s);
        assert!(state.prepare(Operation::Place).is_err());
        state.command(Action::Show(Mode::All));
        state.report.frames=1;
        state.report.copies=14;
        assert!(state.prepare(Operation::Place).is_err());
        state.report.copies=15;
        let (before,id)=state.prepare(Operation::Place).unwrap();
        assert_eq!(before,s.pose());
        state.command(Action::Rotate(1));
        assert_ne!(state.serial,id);
        assert!(state.prepare(Operation::Place).is_err());
        state.report.frames=1;
        state.report.copies=15;
        assert_ne!(state.prepare(Operation::Place).unwrap().0,before);
        state.clear();
        assert!(state.prepare(Operation::Redo).is_ok());
    }

    #[test]
    fn ring_click_expires_obstacles_and_old_frames_even_for_half_turns() {
        let mut state=State::default();
        state.command(Action::Show(Mode::Rings(Some(1))));
        let mut scene=Scene::in_front(Ray::new([0.,2.,0.],[0.,0.,1.]).unwrap());
        let base=scene.pose().unwrap();
        let pivot=scene.pivot();
        scene.track_rings(Ray::new(scene::shift(pivot,1,8.),[gizmo::RADIUS,-8.,0.]).unwrap(),Some(1));
        state.scene=Some(scene);
        state.report.copies=15;
        state.report.frames=2;
        let id=state.serial;
        state.blocked=Some([1,2,3]);
        assert!(!state.mouse(0,true,true));
        assert!(state.mouse(MIDDLE,true,true));
        assert!(state.prepare(Operation::Place).is_err());
        assert!(state.mouse(MIDDLE,false,true));
        assert_ne!(state.serial,id);
        assert_eq!(state.blocked,None);
        assert_eq!(state.scene.unwrap().pose(),Some(base.rotated(1,1)));
        assert!(state.prepare(Operation::Place).is_err());
        state.command(Action::Show(Mode::All));
        assert_eq!(state.scene.unwrap().pose(),Some(base.rotated(1,1)));
        assert!(!state.mouse(MIDDLE,true,true));
    }
}
