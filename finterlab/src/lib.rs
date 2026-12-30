//! Integrated-world placement probe with a purely visual client preview.
mod blueprint;
mod lang;
mod clipboard;
mod format;
mod bridge;
mod gizmo;
mod placement;
mod progress;
mod scene;
mod render;
mod catalog;
mod model_index;
mod silhouette;
mod special;
mod sections;
mod shelf;
mod thumbnail;
mod shortcuts;
mod panel;
mod interface;
mod tips;
mod survival;
mod supplies;
mod guide;
mod smart;
mod outline;
mod orientation;
mod orient_use;
mod inventory;
mod resume_data;
mod resume;

use std::sync::{Arc, Mutex, MutexGuard};
use mod_api::{
    ClientTickPreEvent,InputKeyEvent,KeyAction,ScreenRenderPostEvent,
    ScreenMouseButtonPressedPreEvent,ScreenMouseScrolledPreEvent,
    ScreenCharTypedPreEvent,ScreenKeyPressedPreEvent,
    ClientHost, ClientLevelUnloadEvent, Command, CommandEvent, Flow, Hooks, Identifier,
    ModelBakingCompletedEvent, MouseButtonPreEvent, RegisterClientCommandsEvent,
    PlayerLoggedOutEvent, Registrar, RegistrationContext, ServerHost, RenderGuiPostEvent, StandaloneModelsEvent, SubmitCustomGeometryEvent, Text,
};
use scene::{Tool, Action, Mode, Ray, Scene, AXES, MODES, CONTROLS, Operation, Pos};
use render::{MODELS, Palette, Report};
use lang::Language;

fn language(host:&dyn ClientHost)->Language {
    match host.setting_choice("ui_locale") {
        Some(1)=>Language::Spanish,Some(2)=>Language::English,
        _=>Language::from_code(host.client_session().client_language().as_deref()),
    }
}

fn help(lang:Language)->String {
    [
        lang.text("/flab · Biblioteca de planos y controles","/flab · Plan library and controls"),
        lang.text("Por defecto: R · Anillos   V · Mover   Enter · Fijar guía o colocar en creativo",
            "Defaults: R · Rings   V · Move   Enter · Pin guide or place in creative"),
        lang.text("Supervivencia · Inicio · Todas las capas   Re/Av Pág · Subir/bajar   F8 · Materiales",
            "Survival · Home · All layers   PgUp/PgDn · Up/down   F8 · Materials"),
        lang.text("Guía fija · J por defecto · FinterLab → Construcción",
            "Pinned guide · J by default · FinterLab → Building"),
        "/flab guide · /flab layer up|down|all · /flab resume",
        lang.text("Errores · /flab error next|prev|auto","Errors · /flab error next|prev|auto"),
        lang.text("Creativo · Ctrl+Z · Deshacer   Ctrl+Y · Rehacer","Creative · Ctrl+Z · Undo   Ctrl+Y · Redo"),
        lang.text("/flab cancel · Cancelar la colocación en curso","/flab cancel · Cancel active placement"),
        "/flab pos1 · pos2 · copy · paste · demo",
        "/flab save 1 · load 1 · slots · overwrite 1 (1-9)",
        "/flab import schem 1 · import litematic 1",
        "/flab all · ghost · solid · box · faces · gizmo · here · status · clear",
        "/flab rings [x|y|z|off] · rotate [x|y|z] 90|180|270 · flip x|z",
        "/flab move up|down|east|west|north|south",
        lang.text("/flab overlay on|off · Superponer bloques (activo al abrir un plano)",
            "/flab overlay on|off · Replace blocks (on when opening a plan)"),
        lang.text("/flab check · place (coloca en creativo) · undo · redo",
            "/flab check · place (places blocks in creative) · undo · redo"),
    ].join("\n")
}

fn line(message:String)->Text {
    let mut text=Text::literal(format!("FinterLab · {message}"));
    text.style.color=Some("#C7A0FF".into());
    text
}
const MIDDLE:i32=2;

#[derive(Default)]
struct State {
    lang:Language,
    survival:bool,
    guide:Option<survival::Guide>,
    smart:smart::Assist,
    build:Option<progress::Build>,
    keys:shortcuts::Keyboard,
    capture:Option<clipboard::Capture>,
    scratch:render::Scratch,
    palette: Palette,
    rendering:render::Settings,
    prefs:interface::Preferences,
    settings_loaded:bool,
    corners:[Option<Pos>;2],
    clip:Option<Arc<blueprint::Blueprint>>,
    demo:bool,
    overlay_disabled:bool,
    clip_name:String,
    preview:Option<render::Prepared>,
    catalog:Arc<catalog::Catalog>,
    scene: Option<Scene>,
    mode: Option<Mode>,
    report: Report,
    blocked: Option<Pos>,
    serial: i64,
}
impl State {
    fn busy(&self)->&'static str {
        self.lang.text("Colocación en curso. Espera o usa /flab cancel.",
                       "Placement in progress. Wait or use /flab cancel.")
    }
    fn stop_build(&mut self){
        if self.build.take().is_some(){
            self.serial=self.serial.wrapping_add(1);
            if let Some(view)=&mut self.preview {view.restore_preview();}
            self.report=Report::default();
        }
    }
    fn progress(&mut self,data:&[u8]){
        let (Some(build),Some(clip))=(&mut self.build,&self.clip) else{return;};
        if build.receive(data,clip,self.lang) && let Some(view)=&mut self.preview {
            view.retire(clip,&build.hidden,&build.changed);
        }
    }
    fn apply_rendering(&mut self,settings:render::Settings,explicit_mode:bool){
        if explicit_mode && self.guide.is_none() && matches!(self.mode,Some(Mode::Ghost|Mode::Solid)) {
            self.mode=Some(if settings.solid {Mode::Solid}else{Mode::Ghost});
        }
        self.rendering=settings;
        self.settings_loaded=true;
    }
    fn overlay(&self)->bool {!self.survival && self.mode.is_some_and(|m|m!=Mode::Selection) && !self.overlay_disabled}
    fn active(&self)->Option<&Arc<blueprint::Blueprint>> {
        if self.demo {None} else {self.clip.as_ref()}
    }
    fn expected(&self)->usize {self.active().map_or(scene::COUNT,|c|c.count)}
    fn invalidate(&mut self) {
        self.smart.reset();
        if self.guide.take().is_some(){self.preview=None;self.report=Report::default();}
        self.blocked=None;
        self.serial=self.serial.wrapping_add(1);
    }
    fn clear(&mut self) {
        self.invalidate();
        self.build=None;
        self.keys.suspend();
        self.overlay_disabled=false;
        self.capture=None;
        self.mode=None;
        self.preview=None;
        self.scratch=Default::default();
        self.corners=[None,None];
        self.scene=None;
        self.report=Report::default();
    }
    fn leave_world(&mut self) {
        self.clear();
        self.smart.disconnected();
        self.settings_loaded=false;
        self.clip_name.clear();
        self.clip=None;
        self.demo=false;
    }

    fn prepare(&mut self,op:Operation)->Result<(Option<scene::Pose>,i64),String> {
        if self.build.is_some(){return Err(self.busy().into());}
        if self.survival || self.guide.is_some(){return Err(self.lang.text("La edición del plano requiere creativo.","Plan edits require creative mode.").into());}
        let pose=if matches!(op,Operation::Place|Operation::Check) {
            if let Some(e)=self.preview.as_ref().and_then(|v|v.error.clone()) {return Err(e);}
            if self.report.pending>0 {return Err(self.lang.text("Espera a que se prepare la vista previa.","Wait for the preview to finish preparing.").into());}
            let visible=self.demo || self.rendering.outline.mode(false)!=outline::Display::Hidden;
            let valid=visible && self.mode.is_some_and(Mode::models) && self.report.accounted()==self.expected() && !self.report.incompatible
                && !self.report.no_camera && self.report.frames>0;
            let snapshot=self.scene.filter(|s|valid && !s.dragging()).and_then(|s|s.pose())
                .ok_or(self.lang.text("Usa /flab all y suelta el control cuando veas el plano completo.",
                    "Use /flab all and release the control once the full plan is visible."))?;
            Some(snapshot)
        } else {None};
        self.invalidate();
        Ok((pose,self.serial))
    }

    fn command(&mut self,action:Action)->String {
        let lang=self.lang;
        if self.mode==Some(Mode::Selection) {
            match action {
                Action::Here|Action::Show(_)=>self.clear(),
                Action::Rotate(_)|Action::Turn(_,_)|Action::Flip(_)|Action::Move(_,_)=>{
                    return lang.text("Usa /flab copy antes de mover o girar.","Use /flab copy before moving or rotating.").into();
                }
                _=>{}
            }
        }
        match action {
            Action::Help=>return help(lang),
            Action::Overlay(enabled)=>{
                if self.survival{return lang.text("Superponer solo está disponible en creativo.","Overlay is only available in creative.").into();}
                if self.mode.is_none() || self.mode==Some(Mode::Selection){return lang.text("Muestra un plano primero.","Show a plan first.").into();}
                self.overlay_disabled=!enabled;
                self.invalidate();
                return if enabled {lang.text("Superponer activo · Reemplaza bloques y conserva contenedores.",
                    "Overlay on · Replaces blocks and preserves containers.").into()}
                       else {lang.text("Superponer desactivado · Solo espacio libre.","Overlay off · Empty space only.").into()};
            }
            Action::Clear=>{self.clear();return lang.text("Vista previa eliminada.","Preview cleared.").into();}
            Action::Status=>{
                if let Some(g)=&self.guide {
                    let p=g.total;
                    let mut status=format!("{} · {}/{} {} · {} {} · {} {} · {} {} · {}",
                        g.layer_name(lang),p.done,p.total,lang.text("bloques","blocks"),p.wrong,lang.text("por corregir","to fix"),
                        p.unknown,lang.text("sin verificar","unchecked"),g.view.clip.count-p.total,
                        lang.text("fuera de altura","outside build height"),g.hint(lang));
                    let note=g.view.clip.cargo_notice(lang);
                    if !note.is_empty(){status.push_str(&format!(" · {note}"));}
                    if g.view.clip.omitted>0 {status.push_str(&format!(" · {} {}",g.view.clip.omitted,lang.text("entidades omitidas","entities skipped")));}
                    status.push_str(" · ");
                    status.push_str(&self.report.metrics(lang));
                    return status;
                }
                let Some(mode)=self.mode else {return lang.text("Sin vista previa. Usa /flab all.","No preview. Use /flab all.").into()};
                let mut s=format!("{} · {}",mode.label(lang),self.report.details(lang));
                if let Some(e)=self.preview.as_ref().and_then(|v|v.error.as_ref()) {s.push_str(&format!(" · {}",lang.diagnostic(e.clone())));}
                if self.overlay() {s.push_str(lang.text(" · Superponer activo"," · Overlay on"));}
                if let Some(c)=self.active() {
                    let note=c.cargo_notice(lang);
                    if !note.is_empty(){s.push_str(&format!(" · {note}"));}
                }
                if let Some(scene)=self.scene {
                    let [x,y,z]=scene.min;
                    s.push_str(&format!(" · {} {x} {y} {z} · {}",lang.text("origen","origin"),scene.orientation(lang)));
                    if let Some([a,b,c])=self.blocked {s.push_str(&format!(" · {} {a} {b} {c}",lang.text("obstáculo","obstacle")));}
                }
                return s;
            }
            Action::Library(_)|Action::Request(_)=>return help(lang),
            Action::Rotate(_)|Action::Turn(_,_)|Action::Flip(_)|Action::Move(_,_)=>{
                let Some(scene)=self.scene.as_mut() else {return lang.text("Primero usa /flab all.","Use /flab all first.").into();};
                scene.transform(action);
                let [x,y,z]=scene.min;
                let orientation=scene.orientation(lang);
                self.invalidate();
                self.report=Report::default();
                return format!("{orientation} · {} {x} {y} {z} · /flab check",lang.text("origen","origin"));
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
            lang.text("Botón central sobre el aro para girar 90° o arrastrar. /flab all vuelve a las flechas.",
                "Middle-click a ring to rotate 90° or drag it. /flab all returns to the arrows.")
        } else if self.survival && mode.models() {lang.text("/flab para fijar la guía y ver materiales.","/flab to pin the guide and see materials.")}
          else if mode.models() {lang.text("Gira con /flab rings · /flab check · /flab place coloca bloques reales.",
              "Rotate with /flab rings · /flab check · /flab place places real blocks.")}
          else if mode.axes() {lang.text("Apunta a una flecha y arrastra con el botón central.","Middle-drag an arrow to move.")}
          else {lang.text("Usa /flab here para centrar o /flab clear para quitar.","Use /flab here to center or /flab clear to hide.")};
        format!("{} · {hint}",mode.label(lang))
    }

    fn mouse(&mut self,button:i32,pressed:bool,playing:bool)->bool {
        if self.build.is_some(){return false;}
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
struct FinterLab { inner:Arc<Mutex<State>>, menu:Mutex<shelf::Desk>, resume:Mutex<resume::Tracker> }

impl FinterLab {
    fn library(&self,host:&dyn ClientHost,tool:Tool)->Result<String,String> {
        let lang=self.state().lang;
        if !host.client_session().client_server().is_some_and(|s|s.integrated_local) {
            return Err(lang.text("Abre un mundo local de un jugador.","Open a local single-player world.").into());
        }
        let clip=match tool {
            Tool::Corner(id)=>{
                let hit=host.raycast(64.).ok_or(lang.text("Apunta directamente a un bloque a menos de 64 bloques.","Aim at a block within 64 blocks."))?;
                let p=[hit.block_x,hit.block_y,hit.block_z];
                let mut state=self.state();
                let a=if id==0 {p} else {state.corners[0].ok_or(lang.text("Marca la primera esquina con /flab pos1.","Mark the first corner with /flab pos1."))?};
                let (_,span)=blueprint::corners(a,p)?;
                state.clear();
                state.corners=[Some(a),(id==1).then_some(p)];
                state.mode=Some(Mode::Selection);
                state.scene=Some(Scene::selection(a,p));
                let next=if id==0 {lang.text("Apunta a la esquina opuesta y usa /flab pos2.","Aim at the opposite corner and use /flab pos2.")}
                    else {lang.text("Usa /flab copy.","Use /flab copy.")};
                return Ok(format!("{} {} · {p:?} · {}×{}×{} · {next}",lang.text("Esquina","Corner"),id+1,span[0],span[1],span[2]));
            }
            Tool::Copy=>{
                let [Some(a),Some(b)]=self.state().corners else {
                    return Err(lang.text("Marca dos esquinas con /flab pos1 y /flab pos2.","Mark both corners with /flab pos1 and /flab pos2.").into());
                };
                self.state().capture=Some(clipboard::Capture::new(a,b)?);
                return Ok(lang.text("Copiando por partes. Conserva la zona cargada.","Copying in batches. Keep the area loaded.").into());
            }
            Tool::Paste=>self.state().clip.clone().ok_or(lang.text("Copia o carga un plano primero.","Copy or load a plan first."))?,
            Tool::Demo=>{
                let mut state=self.state();
                state.clear();
                state.demo=true;
                state.mode=Some(Mode::All);
                return Ok(lang.text("Arco de prueba. /flab paste recupera tu copia.","Test arch. Use /flab paste to restore your copy.").into());
            }
            Tool::Save(n,overwrite)=>{
                let (clip,pose)={
                    let state=self.state();
                    if state.demo || state.mode==Some(Mode::Selection) {
                        return Err(lang.text("Muestra primero tu plano con /flab copy o /flab paste.","Show your plan with /flab copy or /flab paste first.").into());
                    }
                    let clip=state.clip.clone().ok_or(lang.text("Copia o importa un plano primero.","Copy or import a plan first."))?;
                    if state.scene.is_some_and(|s|s.dragging()){return Err(lang.text("Suelta el control antes de guardar.","Release the control before saving.").into());}
                    let pose=state.scene.and_then(|s|s.pose()).unwrap_or_else(||scene::Pose::new([0;3],0,false).unwrap());
                    (clip,pose)
                };
                return clipboard::save(host,n,overwrite,&clip,pose,lang);
            }
            Tool::Slots=>return clipboard::slots(host,lang),
            Tool::Load(n)=>Arc::new(clipboard::load(host,n,None)?),
            Tool::Import(n,lite)=>Arc::new(clipboard::load(host,n,Some(lite))?),
        };
        let [w,h,d]=clip.span;
        let count=clip.count;
        let name=match tool {
            Tool::Paste=>self.state().clip_name.clone(),
            Tool::Load(n)=>format!("slot-{n}.schem"),
            Tool::Import(n,lite)=>format!("{n}.{}",if lite {"litematic"}else{"schem"}),
            _=>lang.text("Mi copia","My copy").to_owned(),
        };
        let actors=clip.actors.len();
        let omitted=clip.omitted;
        let note=clip.cargo_notice(lang);
        let details=if note.is_empty(){String::new()}else{format!(" · {note}")};
        self.show_clip(clip,name);
        Ok(format!("{} · {w}×{h}×{d} · {count} {} · {actors} {} · {omitted} {}{details} · /flab",
            lang.text("Plano","Plan"),lang.text("bloques","blocks"),lang.text("entidades","entities"),lang.text("omitidas","skipped")))
    }

    fn show_clip(&self,clip:Arc<blueprint::Blueprint>,name:String) {
        let mut state=self.state();
        state.clear();
        state.clip=Some(clip);
        state.clip_name=name;
        state.demo=false;
        state.mode=Some(Mode::All);
    }

    fn request(&self,host:&mut dyn ClientHost,op:Operation)->Result<(),String>{
        {
            let st=self.state();
            if st.build.is_some(){return Err(st.busy().into());}
        }
        match guide::mode(host) {
            Some(mod_api::GameMode::Survival)=>return self.start_guide(host,op),
            Some(mod_api::GameMode::Creative)=>{},
            _=>return Err(self.state().lang.text("Entra en supervivencia o creativo para usar el plano.","Switch to survival or creative to use the plan.").into()),
        }
        let (prepared,clip,overlay)={
            let mut state=self.state();
            (state.prepare(op),state.active().cloned(),state.overlay())
        };
        let (pose,id)=prepared?;
        if op==Operation::Place && let Some(c)=&clip {
            let mut state=self.state();
            state.build=Some(progress::Build::new(c.data.len(),c.count,state.lang)?);
            if let Some(scene)=&mut state.scene {scene.release();}
            state.blocked=None;
        }
        let result=bridge::request(host,op,pose,id,clip.as_deref(),overlay);
        if result.is_err(){self.state().stop_build();}
        result
    }
    fn cancel_build(&self,host:&mut dyn ClientHost)->Result<String,String>{
        let (pose,serial,lang)={
            let state=self.state();
            let lang=state.lang;
            let Some(build)=&state.build else{return Err(lang.text("Sin colocación activa.","No active placement.").into());};
            if build.cancel_sent {return Ok(lang.text("Cancelación solicitada.","Cancellation requested.").into());}
            let pose=state.scene.and_then(|s|s.pose()).ok_or_else(||state.busy())?;
            (pose,state.serial,lang)
        };
        bridge::cancel(host,pose,serial)?;
        let mut state=self.state();
        if state.serial==serial && let Some(build)=&mut state.build {build.cancel_sent=true;}
        Ok(lang.text("Cancelación solicitada. Espera la respuesta del servidor.",
            "Cancellation requested. Wait for the server response.").into())
    }
    fn state(&self)->MutexGuard<'_,State> {
        self.inner.lock().unwrap_or_else(|p|p.into_inner())
    }
}

#[mod_api::horizon_mod]
impl Hooks for FinterLab {
    fn register(&self,r:&mut dyn Registrar,_:&RegistrationContext) {
        shortcuts::register(r);
        interface::register(r);
        let _=r.register_setting(mod_api::SettingSpec::toggle(smart::KEY,"setting.finterlab.smart",false));
        let _=r.register_setting(mod_api::SettingSpec::range(smart::SLOT,"setting.finterlab.smart_slot",0.,9.,1.,9.));
        let _=r.register_setting(mod_api::SettingSpec::toggle(smart::AUTO,"setting.finterlab.smart_orientation",true));
        let _=r.register_setting(mod_api::SettingSpec::toggle(smart::STRICT,"setting.finterlab.smart_strict",false));
        let _=r.register_setting(mod_api::SettingSpec::toggle(smart::VISUAL,"setting.finterlab.smart_visual",true));
        inventory::register(r,self.inner.clone());
        orient_use::register(r,self.inner.clone());
        render::Settings::register(r);
        bridge::register(r,self.inner.clone());
    }

    fn server_tick(&self,host:&mut dyn ServerHost,event:&mut mod_api::ServerTickEvent<'_>) {
        if matches!(event.phase,mod_api::ServerTickPhase::ServerTickEnd{world_running:true,..}) {
            orient_use::tick();
            inventory::tick(host);
            bridge::tick(host);
        }
    }
    fn player_logged_out(&self,_:&mut dyn ServerHost,event:&mut PlayerLoggedOutEvent<'_>) {
        orient_use::clear();
        inventory::logout(event.player);
        bridge::logout(event.player);
    }

    fn right_click_block(&self,host:mod_api::HostSide<'_>,event:&mut mod_api::RightClickBlockEvent<'_>)->Flow {
        orient_use::click(host,event)
    }
    fn entity_place(&self,host:&mut dyn ServerHost,event:&mut mod_api::EntityPlaceEvent)->Flow {
        orient_use::preview(host,event)
    }

    fn standalone_models(&self,_:&RegistrationContext,event:&mut StandaloneModelsEvent<'_>) {
        event.models.extend(render::model_paths());
        catalog::register(event.forms);
    }

    fn model_baking_completed(&self,host:&mut dyn ClientHost,_:&mut ModelBakingCompletedEvent) {
        let assets=host.render_assets();
        let palette=MODELS.map(|path|{
            Identifier::parse(path).map(|id|assets.model(&id).ok()).unwrap_or(None)
        });
        let mut state=self.state();
        state.palette=palette;
        state.catalog=Arc::default();
        state.preview=None;
        state.report=Report::default();
        drop(state);
        if let Some(p)=self.desk().panel.as_mut(){p.icons=Default::default();}
    }

    fn register_client_commands(&self,_:&mut dyn ClientHost,event:&mut RegisterClientCommandsEvent<'_>) {
        for word in ["flab","flab gui","flab library","flab menu","flab guide","flab resume","flab cancel",
            "flab error next","flab error prev","flab error auto","flab layer up","flab layer down","flab layer all"] {
            event.commands.push(Command::new(word));
        }
        for name in scene::FILE_COMMANDS {for n in 1..=9 {
            event.commands.push(Command::new(&format!("flab {name} {n}")));
        }}
        for word in MODES.iter().map(|(name,_)| *name)
            .chain(CONTROLS.iter().map(|(name,_)|*name)) {
            event.commands.push(Command::new(&format!("flab {word}")));
        }
    }

    fn command(&self,host:&mut dyn ClientHost,event:&mut CommandEvent<'_>)->Flow {
        // Also cover commands fired from chat before the final Enter event.
        self.state().keys.suspend();
        let lang=language(host);
        self.state().lang=lang;
        if matches!(event.command.trim(),"flab"|"flab gui"|"flab library"|"flab menu") {
            // Closing chat can finish after this callback.
            self.desk().open=5;
            return Flow::Cancel;
        }
        let active={
            let st=self.state();
            st.build.as_ref().map(|b|(b.label.clone(),st.busy()))
        };
        if event.command.trim()=="flab cancel" {
            let text=self.cancel_build(host).unwrap_or_else(|e|lang.diagnostic(e));
            let _=host.chat_line(line(text));
            return Flow::Cancel;
        }
        if let Some((status,busy))=active && event.command.split_whitespace().next()==Some("flab") {
            let msg=match event.command.trim(){
                "flab status"=>format!("{status} · {} · /flab cancel",self.state().report.metrics(lang)),
                "flab help"=>help(lang),
                _=>busy.into(),
            };
            let _=host.chat_line(line(msg));
            return Flow::Cancel;
        }
        let guide_action=match event.command.trim() {
            "flab resume"=>Some(self.resume_command(host)),
            "flab guide"=>Some(self.start_guide(host,Operation::Check).map(|_|lang.text("Guía activa · /flab para ver materiales.","Guide active · /flab for materials.").into())),
            "flab layer up"=>Some(self.state().layer(1)),
            "flab layer down"=>Some(self.state().layer(-1)),
            "flab layer all"=>Some(self.state().layer(0)),
            "flab error next"=>Some(self.state().navigate(1)),
            "flab error prev"=>Some(self.state().navigate(-1)),
            "flab error auto"=>Some(self.state().navigate(0)),
            _=>None,
        };
        if let Some(message)=guide_action {
            let _=host.chat_line(line(message.unwrap_or_else(|e|lang.diagnostic(e))));
            return Flow::Cancel;
        }
        let Some(action)=scene::parse(event.command) else {return Flow::Continue;};
        let message=if let Action::Request(op)=action {
            match self.request(host,op) {
                Ok(())=>return Flow::Cancel,
                Err(e)=>lang.diagnostic(e),
            }
        } else if let Action::Library(tool)=action {
            self.library(host,tool).unwrap_or_else(|e|lang.diagnostic(e))
        } else {self.state().command(action)};
        let _=host.chat_line(line(message));
        Flow::Cancel
    }

    fn client_level_unload(&self,_:&mut dyn ClientHost,_:&mut ClientLevelUnloadEvent<'_>) {
        bridge::reset_upload();
        self.reset_resume();
        *self.desk()=shelf::Desk::default();
        self.state().leave_world();
    }

    fn input_key(&self,host:&mut dyn ClientHost,event:&mut InputKeyEvent<'_>) {
        if event.action!=KeyAction::Press {return;}
        if !host.playing() || !host.mouse_grabbed() || !host.window_focused() || host.mod_screen().is_some() {
            self.state().keys.suspend();
            return;
        }
        let operation={
            let mut state=self.state();
            let Some(action)=state.keys.press(event.key,event.action,event.modifiers,true) else {return;};
            if action==shortcuts::Shortcut::Menu {
                state.keys.suspend();
                drop(state);
                self.desk().open=5;
                return;
            }
            if state.build.is_some(){return;}
            if matches!(action,shortcuts::Shortcut::Up|shortcuts::Shortcut::Down) {
                if state.guide.is_some() && let Some(step)=state.keys.page_step(event.key,event.modifiers) {
                    let _=state.layer(step);
                }
                return;
            };
            if state.survival && matches!(action,shortcuts::Shortcut::Undo|shortcuts::Shortcut::Redo){return;}
            if state.scene.is_some_and(|s|s.dragging()) {return;}
            match action {
                shortcuts::Shortcut::Outline=>{
                    let (survival,lang)=(state.survival,state.lang);
                    drop(state);
                    let message=match self.change_outline(host,survival,outline::Change::Cycle) {
                        Ok(v)=>format!("Smart Outline · {}",v.mode(survival).label(lang)),
                        Err(e)=>e,
                    };
                    let _=host.chat_line(line(message));
                    return;
                }
                shortcuts::Shortcut::Smart=>{
                    if state.survival && state.guide.is_some() {
                        drop(state);
                        if let Err(message)=self.toggle_smart(host){let _=host.chat_line(line(message));}
                    }
                    return;
                }
                shortcuts::Shortcut::Undo=>Operation::Undo,
                shortcuts::Shortcut::Redo=>Operation::Redo,
                _ if state.shortcut(action)=>Operation::Place,
                _=>return,
            }
        };
        {
            if let Err(message)=self.request(host,operation) {
                let lang=self.state().lang;
                let _=host.chat_line(line(lang.diagnostic(message)));
            }
        }
    }

    fn setting_changed(&self,host:&mut dyn ClientHost,event:&mut mod_api::SettingChangedEvent<'_>) {
        if event.key.starts_with("ui_") || event.key.starts_with("hud_") {
            let prefs=interface::Preferences::read(host);
            let lang=language(host);
            let mut st=self.state();st.prefs=prefs;st.lang=lang;st.keys.suspend();
            return;
        }
        if matches!(event.key,smart::KEY|smart::SLOT|smart::AUTO|smart::VISUAL|smart::STRICT) {self.read_smart(host);return;}
        let settings=render::Settings::read(host);
        self.state().apply_rendering(settings,event.key=="render_mode");
    }

    fn client_tick_post(&self,host:&mut dyn ClientHost,_:&mut mod_api::ClientTickPostEvent) {
        self.tick_orientation(host);
    }

    fn client_tick_pre(&self,host:&mut dyn ClientHost,_:&mut ClientTickPreEvent) {
        if !self.state().settings_loaded {
            let prefs=interface::Preferences::read(host);
            self.state().prefs=prefs;
            self.read_smart(host);
            let settings=render::Settings::read(host);
            self.state().apply_rendering(settings,false);
        }
        self.tick_resume(host);
        self.tick_inventory(host);
        self.tick_guide(host);
        self.tick_library(host);
        let pending_catalog={
            let state=self.state();
            let active=state.guide.as_ref().map(|g|&g.view.clip).or_else(||state.active());
            active.filter(|clip|!state.catalog.current(clip)).cloned()
        };
        if let Some(clip)=pending_catalog {
            let resolved=catalog::Catalog::load(host,&clip);
            let mut state=self.state();
            state.catalog=Arc::new(resolved);
            state.preview=None;
        }
        if let Some(serial)=bridge::pump(host){
            let mut state=self.state();
            if state.serial==serial {state.stop_build();}
        }else if !bridge::uploading() {
            let mut state=self.state();
            if state.build.as_mut().is_some_and(progress::Build::expired) {
                // A lost final reply may follow a committed edit. Disarm the
                // preview instead of enabling another placement at this pose.
                state.clear();
                let lang=state.lang;
                drop(state);
                let _=host.chat_line(line(lang.text("Sin confirmación. Revisa el chat y la zona antes de volver a colocar.",
                    "No confirmation. Check chat and the area before placing again.").into()));
            }
        }
        let pending=self.state().capture.take();
        if let Some(mut job)=pending {
            match job.step(host) {
                Ok(None)=>self.state().capture=Some(job),
                Ok(Some(c))=>{
                    let lang=self.state().lang;
                    let msg=format!("{} · {} {} · {} {} · {} {}.",lang.text("Copia lista","Copy ready"),
                        c.count,lang.text("bloques","blocks"),c.actors.len(),lang.text("entidades","entities"),c.omitted,lang.text("omitidas","skipped"));
                    self.show_clip(Arc::new(c),lang.text("Mi copia","My copy").into());
                    let _=host.chat_line(line(msg));
                }
                Err(e)=>{let message=self.state().lang.diagnostic(e);let _=host.chat_line(line(message));}
            }
        }
    }

    fn screen_render_post(&self,host:&dyn ClientHost,event:&mut ScreenRenderPostEvent<'_>) {
        self.state().keys.suspend();
        if host.mod_screen()!=Some(shelf::ID){return;}
        let panel=self.desk().panel.clone();
        let Some(mut panel)=panel else {return;};
        {
            let state=self.state();
            panel.busy=state.build.is_some();
            panel.stats=state.guide.as_ref().map(|g|g.total);
            if let Some(g)=&state.guide {
                if panel.page==shelf::Page::Building {panel.guidance=g.hint(panel.lang);}
                if matches!(panel.page,shelf::Page::Guide|shelf::Page::Building|shelf::Page::Project) {
                    panel.progress=Some(g.layer_name(panel.lang));
                }
            }
            panel.smart=state.smart.enabled;
            panel.smart_slot=state.smart.slot;
            panel.auto=state.smart.auto;
            panel.strict=state.smart.strict;
            panel.visual=state.smart.visual;
        }
        let (targets,rows,offset)=panel::paint(&mut *event.draw,event.screen.mouse,&panel,|id,draw,at,size|{
            panel.icons.draw(host,id,draw,at,size)
        });
        let hover=tips::draw(event.draw,&panel,&targets,event.screen.mouse,host.millis());
        if let Some(p)=self.desk().panel.as_mut() {
            p.hover=hover;
            p.busy=panel.busy;
            p.targets=targets;
            p.rows=rows;
            p.offset=offset;
        }
    }

    fn screen_mouse_button_pressed_pre(&self,host:&dyn ClientHost,event:&mut ScreenMouseButtonPressedPreEvent<'_>)->Flow {
        if host.mod_screen()!=Some(shelf::ID) || event.button!=0 {return Flow::Continue;}
        if let Some(p)=self.desk().panel.as_mut() {p.click(event.screen.mouse);}
        Flow::Cancel
    }

    fn screen_mouse_dragged_pre(&self,host:&dyn ClientHost,event:&mut mod_api::ScreenMouseDraggedPreEvent<'_>)->Flow {
        if host.mod_screen()!=Some(shelf::ID) || event.button!=0 {return Flow::Continue;}
        if let Some(p)=self.desk().panel.as_mut(){p.drag_to(event.screen.mouse);}
        Flow::Cancel
    }
    fn screen_mouse_button_released_pre(&self,host:&dyn ClientHost,event:&mut mod_api::ScreenMouseButtonReleasedPreEvent<'_>)->Flow {
        if host.mod_screen()!=Some(shelf::ID) || event.button!=0 {return Flow::Continue;}
        if let Some(p)=self.desk().panel.as_mut(){
            if p.drag.is_some(){
                p.drag_to(event.screen.mouse);p.drag=None;
                p.queue(shelf::Click::Preference(interface::Edit::Position));
            }else {p.release_slider(event.screen.mouse);}
        }
        Flow::Cancel
    }
    fn screen_mouse_scrolled_pre(&self,host:&dyn ClientHost,event:&mut ScreenMouseScrolledPreEvent<'_>)->Flow {
        if host.mod_screen()!=Some(shelf::ID){return Flow::Continue;}
        if let Some(p)=self.desk().panel.as_mut() {
            use shelf::Click::*;
            if p.confirm.is_some() {return Flow::Cancel;}
            let dy=event.scroll[1];
            let over_model=p.targets.iter().any(|(r,c)|*c==Model && shelf::inside(*r,event.screen.mouse));
            if dy!=0. {
                if p.dropdown || p.capture.is_some() || p.number.is_some(){return Flow::Cancel;}
                if p.page==shelf::Page::Controls {p.queue(Scroll(if dy<0. {1}else{-1}));}
                else if p.page==shelf::Page::Materials {p.queue(if dy<0. {MatNext}else{MatPrev});}
                else if over_model {p.queue(View(if dy>0. {1}else{-1}));}
                else if p.page==shelf::Page::Builds {p.queue(if dy<0. {Next}else{Prev});}
            }
        }
        Flow::Cancel
    }

    fn screen_key_pressed_pre(&self,host:&dyn ClientHost,event:&mut ScreenKeyPressedPreEvent<'_>)->Flow {
        // Mark the origin even when Enter will close someone else's screen.
        self.state().keys.suspend();
        if host.mod_screen()!=Some(shelf::ID){return Flow::Continue;}
        if self.desk().panel.as_mut().is_some_and(|p|p.key_event(event.key,event.modifiers,event.repeat)) {Flow::Cancel}
        else {Flow::Continue}
    }

    fn screen_char_typed_pre(&self,host:&dyn ClientHost,event:&mut ScreenCharTypedPreEvent<'_>)->Flow {
        if host.mod_screen()!=Some(shelf::ID){return Flow::Continue;}
        if let Some(p)=self.desk().panel.as_mut() {p.push(Some(event.c));}
        Flow::Cancel
    }

    fn interaction_key_mapping_triggered(&self,host:&mut dyn ClientHost,event:&mut mod_api::InteractionKeyMappingTriggeredEvent)->Flow {
        if event.key==mod_api::InteractionKey::Use && event.hand==mod_api::Hand::Main &&
            self.smart_use(host,event.attempt) {
            event.swing_hand=false;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn mouse_button_pre(&self,host:&mut dyn ClientHost,event:&mut MouseButtonPreEvent)->Flow {
        if event.button!=MIDDLE {return Flow::Continue;}
        let playing=host.playing() && host.mouse_grabbed();
        if self.state().mouse(event.button,event.pressed,playing) {Flow::Cancel}
        else {Flow::Continue}
    }

    fn submit_custom_geometry(&self,host:&dyn ClientHost,event:&mut SubmitCustomGeometryEvent<'_>) {
        // The placement acknowledgement clears the ghost. Keep history keys
        // armed on ordinary world frames even when there is no active scene.
        let playing=host.playing() && host.mouse_grabbed() && host.mod_screen().is_none()
            && host.window_focused() && self.desk().open==0;
        let configure=playing && self.state().keys.bindings.is_none();
        let bindings=configure.then(||(shortcuts::Bindings::read(host),language(host)));
        let mode={
            let mut state=self.state();
            if let Some((bindings,lang))=bindings {
                state.lang=lang;
                let survival=state.survival;
                state.keys.configure(bindings,lang,survival);
            }
            if !playing {state.keys.suspend();}
            state.keys.armed=playing;
            match &state.build {
                Some(b) if matches!(b.counts.stage,progress::Stage::Reverting|progress::Stage::Cancelling)=>None,
                Some(_)=>Some(Mode::Ghost),
                None=>state.mode,
            }
        };
        let Some(mode)=mode else {return};
        let camera=host.camera();
        let Some((cam,ray))=camera.as_ref().and_then(|cam|Ray::from_view(event.view.camera,&cam.view).map(|r|(cam,r))) else {
            let mut state=self.state();
            if let Some(s)=state.scene.as_mut(){s.release();}
            state.keys.suspend();
            state.report.no_camera=true;
            return;
        };
        let interactive=mode.axes() && playing;
        // No host calls while the state mutex is held.
        let (scene,palette,frames,blocked,clip,mut cache,serial,mut scratch,guide,settings,hidden,survival,target)={
            let mut state=self.state();
            let clip=state.active().cloned();
            let size=state.rendering.gizmo_size;
            let scene=state.scene.get_or_insert_with(||match &clip {
                Some(c)=>Scene::for_clip(ray,c.span),None=>Scene::in_front(ray)
            });
            let before=scene.pose();
            if mode.axes(){scene.project_handles(ray.eye,&cam.view,&cam.projection,size);}
            if !interactive {scene.release();}
            else if let Mode::Rings(only)=mode {scene.track_rings(ray,only);}
            else {
                scene.track(ray);
                if scene.dragging(){scene.project_handles(ray.eye,&cam.view,&cam.projection,size);}
            }
            let snapshot=*scene;
            if before!=snapshot.pose() {state.invalidate();state.report=Report::default();}
            let legacy=state.rendering.outline.mode(state.survival)==outline::Display::Hologram;
            let guide=state.guide.as_ref().map(|g|g.render_view(legacy && state.rendering.solid));
            let target=state.guide.as_ref().and_then(|g|g.pointed);
            let hidden=state.build.as_ref().map(|b|b.hidden.clone());
            let mut settings=state.rendering;
            // Always use the optimized visibility path during placement, even
            // when the player disabled a culling option for inspection.
            if hidden.is_some(){
                settings.opacity=render::Opacity::default();
                settings.faces=true;
                settings.frustum=true;
            }
            (snapshot,state.palette,state.report.frames,state.blocked,clip,state.preview.take(),state.serial,std::mem::take(&mut state.scratch),guide,settings,hidden,state.survival,target)
        };
        let source=guide.as_ref().map(|g|g.clip.as_ref()).or(clip.as_deref());
        let view=if let Some(source)=source.filter(|_|mode.models()) {
            let Some(pose)=scene.pose() else {self.state().report=Report::default();return;};
            if cache.as_ref().is_none_or(|v|!v.matches(pose)) {
                let catalog=self.state().catalog.clone();
                cache=Some(render::prepare(host,source,pose,guide.is_some(),settings.faces,cache,&catalog));
            }
            cache.as_mut().map(|v|{v.set_faces(settings.faces);(v,source)})
        } else {None};
        let stroke=if view.is_some() && hidden.is_none() && settings.outline.mode(survival).outlines()
            && cam.position==event.view.camera {
            host.window_size().and_then(|size|render::StrokeView::new(&cam.view,&cam.projection,size))
        }else{None};
        let frustum=camera.filter(|c|settings.frustum && c.position==event.view.camera)
            .and_then(|c|sections::Frustum::new(&c.view,&c.projection));
        let mut next=render::draw_scene(&mut *event.draw,&scene,mode,palette,blocked,ray.eye,frustum,stroke,view,&mut scratch,guide.as_ref(),settings,
            hidden.as_ref().map_or(&[],|v|v.as_slice()),survival,target);
        next.frames=frames.saturating_add(1);
        let mut state=self.state();
        if state.serial==serial {
            state.scratch=scratch;
            if let Some(g)=state.guide.as_mut() {g.eye=Some(ray.eye);}
            state.report=next;
            state.preview=cache;
        }
    }

    fn render_gui_post(&self,host:&dyn ClientHost,event:&mut RenderGuiPostEvent<'_>) {
        if !host.playing() || host.mod_screen()==Some(shelf::ID) {return;}
        let (mode,scene,report,expected,second,hints,actors,omitted,overlay,lang,hud,progress,prefs,error)={
            let state=self.state();
            let Some(mode)=state.mode else {return};
            if !state.prefs.enabled {return;}
            let hud=state.guide.as_ref().map(|g|guide::Hud::new(g,state.report,state.lang,state.keys.guide_hints.clone(),&state.smart,state.prefs,state.scene));
            (mode,state.scene,state.report,state.expected(),state.corners[1].is_some(),state.keys.hints.clone(),
                state.active().map_or(0,|c|c.actors.len()),state.active().map_or(0,|c|c.omitted),state.overlay(),state.lang,hud,
                state.build.as_ref().map(|b|(b.label.clone(),b.counts)),state.prefs,
                state.preview.as_ref().and_then(|v|v.error.clone()))
        };
        let draw=&mut *event.draw;
        if let Some((label,counts))=progress {
            let color=if matches!(counts.stage,progress::Stage::Reverting|progress::Stage::Paused){0xffff9975}else{0xffbeadff};
            prefs.draw(draw,&[(&label,color)],Some(counts.done as f32/counts.total.max(1) as f32),None);
            return;
        }
        if let Some(hud)=hud {hud.draw(draw,prefs);return;}
        if let Some(e)=error.filter(|_|mode.models()) {
            let msg=lang.diagnostic(e);
            let (reason,state)=msg.split_once(" · ").unwrap_or((&msg,"/flab status"));
            prefs.draw(draw,&[(reason,panel::RED),(state,panel::PAPER)],None,None);
            return;
        }
        let reduced=||lang.text("Vista reducida","Partial preview").to_string();
        let entities=||format!("{actors} ent. · {omitted} {}",lang.text("omitidas","skipped"));
        let release=lang.text("Suelta para fijar","Release to confirm");
        let mut color=panel::PAPER;
        let line=if report.failed() {
            color=0xffffa679;
            lang.text("FinterLab  ·  Revisa /flab status","FinterLab  ·  Check /flab status").to_owned()
        } else if report.pending>0 {
            format!("FinterLab · {} · {}",lang.text("Preparando secciones","Preparing sections"),report.pending)
        } else if let Some(scene)=scene {
            let [w,h,d]=scene.size();
            let suffix=if mode==Mode::Selection {
                if second {lang.text("Selección · /flab copy","Selection · /flab copy").into()}
                else {lang.text("Esquina 1 · /flab pos2","Corner 1 · /flab pos2").into()}
            } else if let Mode::Rings(only)=mode {
                if let Some(spin)=scene.spin {
                    color=0xffffd56a;
                    if spin.moved {
                        format!("{}  {:+}°  ·  {release}",AXES[spin.hit.axis],(spin.steps%4)*90)
                    } else {format!("{}  ·  {}",AXES[spin.hit.axis],lang.text("Suelta para girar 90°","Release to rotate 90°"))}
                } else if let Some(axis)=scene.axis() {
                    color=0xffffd56a;
                    format!("{}  ·  {}",AXES[axis],lang.text("Clic central o arrastra","Middle-click or drag"))
                } else if let Some(axis)=only {
                    color=render::AXIS_COLORS[axis];
                    format!("{} {}  ·  {}",lang.text("Anillo","Ring"),AXES[axis],lang.text("Apunta al aro","Aim at the ring"))
                } else {lang.text("Anillos  ·  Apunta a un aro","Rings  ·  Aim at a ring").to_string()}
            } else if let Some(axis)=scene.axis() {
                color=render::AXIS_COLORS[axis];
                if scene.dragging() {
                    format!("{}  {}  ·  {release}",AXES[axis],scene.min[axis])
                } else {format!("{}  ·  {}",AXES[axis],lang.text("Arrastra con botón central","Drag with middle button"))}
            } else {mode.label(lang).to_string()};
            let suffix=if report.sampled>0 || report.outlines_partial {reduced()}else{suffix};
            let suffix=if prefs.show[6] && actors+omitted>0 {format!("{suffix} · {}",entities())}else{suffix};
            let suffix=if report.approximate>0 {
                format!("{suffix} · {} {}",report.approximate,lang.text("aprox.","approx."))
            } else {suffix};
            let mut fields=vec![suffix];
            if prefs.show[0]{fields.push(format!("{w}×{h}×{d}"));}
            if prefs.show[1]{fields.push(scene.orientation(lang));}
            if prefs.show[3] && mode.models(){fields.push(format!("{expected} {}",lang.text("bloques","blocks")));}
            if prefs.show[4] && mode.models() && !prefs.compact {
                fields.push(format!("{} {}",report.copies+report.excluded,lang.text("en vista","in view")));
            }
            fields.join(" · ")
        } else {lang.text("FinterLab  ·  Esperando vista  ·  /flab status","FinterLab  ·  Waiting for preview  ·  /flab status").to_owned()};
        let line=if overlay {color=0xffffc48d;format!("{} · {line}",lang.text("Superponer","Overlay"))}else{line};
        let keys=hints.as_deref().filter(|_|mode.models() && !report.failed() && scene.is_some_and(|s|!s.dragging()));
        prefs.draw(draw,&[(&line,color)],None,keys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preparing_or_failed_frames_cannot_authorize_creative_edits(){
        let mut state=State{mode:Some(Mode::All),scene:Some(Scene::from_pose(scene::Pose::new([0;3],0,false).unwrap())),..Default::default()};
        state.report=Report{frames:1,copies:5,excluded:8,sampled:2,pending:1,..Default::default()};
        assert!(state.prepare(Operation::Place).is_err());
        state.report.pending=0;
        state.report.incompatible=true;
        assert!(state.prepare(Operation::Place).is_err());
        state.report.incompatible=false;
        state.rendering.outline.modes[0]=outline::Display::Hidden;
        assert!(state.prepare(Operation::Place).is_err());
        state.rendering.outline.modes[0]=outline::Display::Combined;
        assert!(state.prepare(Operation::Check).is_ok());
        assert!(state.prepare(Operation::Place).is_ok());
    }
    #[test]
    fn help_preserves_commands_and_describes_layer_reset_in_both_languages(){
        for (lang,key) in [(Language::Spanish,"Inicio · Todas las capas"),(Language::English,"Home · All layers")]{
            let mut state=State{lang,..Default::default()};
            let help=state.command(Action::Help);
            assert!(help.contains(key));
            for cmd in ["/flab layer up|down|all","/flab error next|prev|auto","/flab import schem","/flab check"] {
                assert!(help.contains(cmd));
            }
        }
    }
    #[test]
    fn language_switch_keeps_progress_selected_error_and_coordinates() {
        let mut st=State{survival:true,lang:Language::English,..Default::default()};
        let mut clip=blueprint::Blueprint::new([2,1,1],vec!["minecraft:red_candle[candles=3]".into()],vec![1,1]).unwrap();
        clip.skipped_blocks=4;
        let mut guide=survival::Guide::new(Arc::new(clip),[-4,68,3],(-64,384)).unwrap();
        guide.scan(|p,_|if p[0]==-4 {survival::Mark::Done}else{survival::Mark::Add2});
        st.guide=Some(guide);
        assert!(st.navigate(1).unwrap().contains("Add red candle ×2 · -3 68 3"));
        let english=st.command(Action::Status);
        assert!(english.contains("All · 1/2 blocks") && english.contains("4 blocks skipped"));
        st.lang=Language::Spanish;
        let spanish=st.command(Action::Status);
        assert!(spanish.contains("Todas · 1/2 bloques") && spanish.contains("Añade red candle ×2 · -3 68 3"));
        assert_eq!(st.guide.as_ref().unwrap().view.selected,Some(1));
        st.lang=Language::English;
        assert_eq!(st.layer(1).unwrap(),"Guide · Y 68");
        assert!(st.navigate(0).unwrap().contains("Nearest first"));
    }

    #[test]
    fn survival_never_prepares_edits_and_releases_the_guide_safely() {
        let mut st=State::default();
        st.set_survival(true);
        st.command(Action::Show(Mode::Ghost));
        let pose=scene::Pose::new([0;3],0,false).unwrap();
        st.scene=Some(Scene::in_front(Ray::new([0.,2.,0.],[0.,0.,1.]).unwrap()));
        st.report.frames=1;
        st.report.copies=scene::COUNT;
        for op in [Operation::Place,Operation::Check,Operation::Undo,Operation::Redo] {
            assert!(st.prepare(op).is_err());
        }
        assert!(!st.overlay());
        let demo=Arc::new(survival::arch(pose).unwrap());
        st.guide=Some(survival::Guide::new(demo.clone(),pose.min,(-64,384)).unwrap());
        st.shortcut(shortcuts::Shortcut::Move);
        assert!(st.guide.is_none() && st.scene.is_some());
        st.guide=Some(survival::Guide::new(demo,pose.min,(-64,384)).unwrap());
        st.set_survival(false);
        assert!(st.guide.is_none() && st.scene.is_none());
        assert!(st.prepare(Operation::Place).is_err());
    }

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

    #[test]
    fn selection_never_places_demo_and_paste_survives_clear() {
        let mut st=State::default();
        let clip=blueprint::Blueprint::new([2,1,1],vec!["minecraft:stone".into()],vec![1,0]).unwrap();
        st.clip=Some(Arc::new(clip));
        st.mode=Some(Mode::Selection);
        st.scene=Some(Scene::selection([1;3],[2;3]));
        st.report.frames=1;st.report.copies=1;
        assert!(st.prepare(Operation::Place).is_err());
        st.command(Action::Show(Mode::All));
        assert!(st.scene.is_none());
        st.scene=Some(Scene::selection([1;3],[2,1,1]));
        st.report.frames=1;st.report.copies=1;
        assert!(st.prepare(Operation::Place).is_ok());
        st.clear();
        assert_eq!(st.expected(),1);
        st.demo=true;
        assert_eq!(st.expected(),scene::COUNT);
        assert!(st.clip.is_some());
    }

    #[test]
    fn overlay_is_scoped_to_visible_preview(){
        let mut state=State::default();
        state.command(Action::Overlay(true));
        assert!(!state.overlay());
        state.command(Action::Show(Mode::All));
        assert!(state.overlay());
        state.command(Action::Overlay(false));
        assert!(!state.overlay());
        state.command(Action::Show(Mode::Ghost));
        assert!(!state.overlay());
        state.command(Action::Clear);
        assert!(!state.overlay());
        state.command(Action::Show(Mode::All));
        assert!(state.overlay());
        state.command(Action::Overlay(false));
        state.clear();
        state.mode=Some(Mode::Selection);
        assert!(!state.overlay());
    }
}
