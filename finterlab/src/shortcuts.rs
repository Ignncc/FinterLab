//! Keyboard shortcuts are armed by a rendered world frame. Horizon can report
//! a key *after* that same key dismissed a screen, including the chat screen.
use mod_api::{ClientHost,KeyAction,KeyRegistration,KeyConflictContext,Registrar};
use crate::{State,scene::Mode,lang::Language,shelf::ID};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Shortcut { Rings, Move, Place, Undo, Redo, AllLayers, Smart, Outline }
const KEYS:[(Shortcut,&str,&str);8]=[
    (Shortcut::Rings,"rings","key.keyboard.r"),
    (Shortcut::Move,"move","key.keyboard.v"),
    (Shortcut::Place,"place","key.keyboard.enter"),
    (Shortcut::Undo,"undo","key.keyboard.z"),
    (Shortcut::Redo,"redo","key.keyboard.y"),
    (Shortcut::AllLayers,"all_layers","key.keyboard.home"),
    (Shortcut::Smart,"smart","key.keyboard.j"),
    (Shortcut::Outline,"outline","key.keyboard.o"),
];
const ALL:usize=Shortcut::AllLayers as usize;
const SMART:usize=Shortcut::Smart as usize;
const OUTLINE:usize=Shortcut::Outline as usize;
fn default_mods(action:Shortcut)->u32 {
    if matches!(action,Shortcut::Undo|Shortcut::Redo){2}else{0}
}

pub fn register(r:&mut dyn Registrar) {
    for (action,id,key) in KEYS {
        r.register_key_mapping(KeyRegistration::new(id,key).label(&format!("key.finterlab.{id}"))
            .modifiers(mod_api::ClientModifiers::new(default_mods(action))).context(KeyConflictContext::InGame));
    }
}

#[derive(Clone,Debug)]
pub struct Bindings {
    keys:[(String,u32);KEYS.len()],
    external:[bool;KEYS.len()],
}
impl Bindings {
    pub fn read(host:&dyn ClientHost)->Self {
        let keys=KEYS.map(|(action,id,default)|host.mod_key(ID,id)
            .map(|(key,mods)|(key,mods.bits)).unwrap_or_else(||(default.into(),default_mods(action))));
        let mut bindings=Self{keys,external:[false;KEYS.len()]};
        // Only refresh on control reactivation or when opening F8, never per tick.
        if [ALL,SMART,OUTLINE].iter().any(|&i|bindings.keys[i].0!="key.keyboard.unknown") {
            bindings.check_external(&host.all_keybinds());
        }
        bindings
    }
    fn check_external(&mut self,registered:&[mod_api::RegisteredKeyBind]){
        for i in [ALL,SMART,OUTLINE] {
            let (key,bits)=&self.keys[i];
            // Extras tests the physical shader key even with modifiers held.
            self.external[i]=registered.iter().any(|b|b.owner!=ID && b.key==*key &&
                (b.modifiers==*bits || b.owner.is_empty() && b.id=="horizon.shader_pack") &&
                b.context.conflicts(KeyConflictContext::InGame));
        }
    }
    fn reserved(key:&str,bits:u32)->bool {
        bits==0 && matches!(key,"key.keyboard.f8"|"key.keyboard.page.up"|"key.keyboard.page.down")
    }

    fn resolve(&self,key:&str,bits:u32)->Option<Shortcut> {
        if !key.starts_with("key.keyboard.") || key=="key.keyboard.unknown" {return None;}
        let mut found=None;
        for (i,(binding,mods)) in self.keys.iter().enumerate() {
            let keypad=KEYS[i].0==Shortcut::Place && binding=="key.keyboard.enter" && key=="key.keyboard.keypad.enter";
            if (binding==key || keypad) && bits==*mods {
                if found.is_some(){return None;}
                found=Some(KEYS[i].0);
            }
        }
        found.filter(|&action|!matches!(action,Shortcut::AllLayers|Shortcut::Smart|Shortcut::Outline) ||
            !(self.external[action as usize] || Self::reserved(key,bits)))
    }

    fn label(&self,i:usize,lang:Language)->String {
        let (key,bits)=&self.keys[i];
        let key=match key.as_str() {
            "key.keyboard.enter"=>"Enter".to_string(),
            "key.keyboard.keypad.enter"=>"Num Enter".into(),
            "key.keyboard.home"=>lang.text("Inicio","Home").into(),
            "key.keyboard.unknown"=>"–".into(),
            _=>key.strip_prefix("key.keyboard.").unwrap_or(key).to_uppercase(),
        };
        format!("{}{}{}{}",if bits&2!=0{"Ctrl+"}else{""},if bits&1!=0{"Shift+"}else{""},
                if bits&4!=0{"Alt+"}else{""},key)
    }
    pub fn warning(&self,lang:Language)->Option<String>{
        for (i,(key,bits)) in self.keys.iter().enumerate(){
            if i==ALL && key.starts_with("key.mouse.") {
                return Some(lang.text("Todas las capas requiere una tecla del teclado.",
                    "All layers requires a keyboard key.").into());
            }
            if i==SMART && key.starts_with("key.mouse.") {
                return Some(lang.text("La colocación asistida requiere una tecla del teclado.",
                    "Smart Placement needs a keyboard key.").into());
            }
            if i==OUTLINE && key.starts_with("key.mouse.") {
                return Some(lang.text("Smart Outline requiere una tecla del teclado.",
                    "Smart Outline needs a keyboard key.").into());
            }
            if key=="key.keyboard.f8" && *bits==0 {
                return Some(lang.text("F8 abre la biblioteca · Cambia el atajo en Controles",
                    "F8 opens the library · Change the key in Controls").into());
            }
            if key.starts_with("key.keyboard.") && key!="key.keyboard.unknown" &&
                self.resolve(key,*bits).is_none() {
                return Some(format!("{} {}",self.label(i,lang),lang.text("repetido · Revisa Controles → FinterLab",
                    "conflict · Check Controls → FinterLab")));
            }
        }
        None
    }
    pub fn all_layers_label(&self,lang:Language)->Option<String>{
        let (key,bits)=&self.keys[ALL];
        if self.resolve(key,*bits)!=Some(Shortcut::AllLayers){return None;}
        Some(self.label(ALL,lang))
    }
    pub fn smart_label(&self,lang:Language)->Option<String>{
        let (key,bits)=&self.keys[SMART];
        (self.resolve(key,*bits)==Some(Shortcut::Smart)).then(||self.label(SMART,lang))
    }
    pub fn outline_label(&self,lang:Language)->Option<String>{
        let (key,bits)=&self.keys[OUTLINE];
        (self.resolve(key,*bits)==Some(Shortcut::Outline)).then(||self.label(OUTLINE,lang))
    }
    fn hints(&self,lang:Language,survival:bool)->String {
        self.warning(lang).unwrap_or_else(||{
            let action=if survival {lang.text("Fijar guía","Pin guide")}else{lang.text("Colocar","Place")};
            format!("{} {}   ·   {} {}   ·   {} {action}",self.label(0,lang),lang.text("Anillos","Rings"),
                self.label(1,lang),lang.text("Mover","Move"),self.label(2,lang))
        })
    }
    fn guide_hints(&self,lang:Language)->String {
        self.warning(lang).unwrap_or_else(||{
            let mut text=String::new();
            if let Some(key)=self.all_layers_label(lang){
                text.push_str(&format!("{key} · {}    ",lang.text("Todas","All layers")));
            }
            text.push_str(lang.text("Re/Av Pág · Capas    F8 · Materiales","PgUp/PgDn · Layers    F8 · Materials"));
            if self.keys[1].0!="key.keyboard.unknown" {
                text.push_str(&format!("    {} · {}",self.label(1,lang),lang.text("Mover","Move")));
            }
            text
        })
    }
}

#[derive(Default)]
pub struct Keyboard {
    pub bindings:Option<Bindings>,
    pub hints:Option<std::sync::Arc<str>>,
    pub guide_hints:Option<std::sync::Arc<str>>,
    pub armed:bool,
}
impl Keyboard {
    pub fn configure(&mut self,bindings:Bindings,lang:Language,survival:bool) {
        self.hints=Some(bindings.hints(lang,survival).into());
        self.guide_hints=Some(bindings.guide_hints(lang).into());
        self.bindings=Some(bindings);
    }
    pub fn suspend(&mut self){*self=Self::default();}
    pub fn press(&self,key:&str,action:KeyAction,bits:u32,playing:bool)->Option<Shortcut>{
        if !playing || !self.armed || action!=KeyAction::Press {return None;}
        self.bindings.as_ref()?.resolve(key,bits)
    }
    // A rejected binding must not fall through to a different layer action.
    pub fn page_step(&self,key:&str,bits:u32)->Option<i32>{
        if !self.armed || bits!=0 {return None;}
        let step=match key {
            "key.keyboard.page.up"=>1,
            "key.keyboard.page.down"=>-1,
            _=>return None,
        };
        let assigned=self.bindings.as_ref()?.keys.iter().any(|(k,m)|k==key && *m==bits);
        (!assigned).then_some(step)
    }
}

impl State {
    /// Switching the handles does not move the model or invalidate an
    /// otherwise identical visual snapshot. Only the placement route writes.
    pub fn shortcut(&mut self,shortcut:Shortcut)->bool {
        let Some(mode)=self.mode else {return false;};
        if mode==Mode::Selection {return false;}
        let Some(scene)=self.scene.as_mut() else {return false;};
        if scene.dragging(){return false;}
        let target=match shortcut {
            Shortcut::AllLayers=>{
                if self.survival && self.guide.is_some(){let _=self.layer(0);}
                return false;
            }
            Shortcut::Rings=>Mode::Rings(None),
            Shortcut::Move=>Mode::All,
            Shortcut::Place=>return mode.models(),
            Shortcut::Undo|Shortcut::Redo|Shortcut::Smart|Shortcut::Outline=>return false,
        };
        if mode!=target {
            scene.release();
            self.mode=Some(target);
            if self.guide.is_some(){self.invalidate();}
            if !mode.models(){self.report=Default::default();}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Action,Operation,Ray,Scene};
    fn keys()->Keyboard {
        let mut k=Keyboard::default();
        let keys=KEYS.map(|(op,_,key)|(key.to_string(),default_mods(op)));
        k.configure(Bindings{keys,external:[false;KEYS.len()]},Language::Spanish,false);
        k.armed=true;
        k
    }
    fn ready()->State {
        let mut s=State::default();
        s.scene=Some(Scene::selection([17,-53,-12],[25,-51,-5]));
        s.mode=Some(Mode::All);
        s.report.frames=10;
        s.report.copies=s.expected();
        s
    }
    #[test]
    fn outline_key_can_be_rebound_and_yields_to_conflicts() {
        let mut k=keys().bindings.unwrap();
        assert_eq!(k.resolve("key.keyboard.o",0),Some(Shortcut::Outline));
        let mut other=mod_api::RegisteredKeyBind::default();
        other.key="key.keyboard.o".into();
        other.context=KeyConflictContext::InGame;
        k.check_external(&[other]);
        assert_eq!(k.outline_label(Language::Spanish),None);
        k.keys[OUTLINE]=("key.keyboard.page.up".into(),0);
        k.check_external(&[]);
        assert_eq!(k.resolve("key.keyboard.page.up",0),None);
        k.keys[OUTLINE]=("key.keyboard.o".into(),2);
        assert_eq!(k.outline_label(Language::English).as_deref(),Some("Ctrl+O"));
    }
    #[test]
    fn structure_fix_space_only_places_when_rebound_and_pressed_once() {
        let mut k=keys();
        let space="key.keyboard.space";
        assert_eq!(k.press(space,KeyAction::Press,0,true),None);
        k.bindings.as_mut().unwrap().keys[Shortcut::Place as usize]=(space.into(),0);
        assert_eq!(k.press(space,KeyAction::Press,0,true),Some(Shortcut::Place));
        assert_eq!(k.press(space,KeyAction::Repeat,0,true),None);
        k.suspend();
        assert_eq!(k.press(space,KeyAction::Press,0,true),None);
    }
    #[test]
    fn default_shortcuts_only_fire_on_fresh_unmodified_gameplay_presses() {
        let k=keys();
        for (op,_,key) in KEYS.iter().copied().filter(|(op,_,_)|default_mods(*op)==0) {
            assert_eq!(k.press(key,KeyAction::Press,0,true),Some(op));
            for a in [KeyAction::Release,KeyAction::Repeat] {
                assert_eq!(k.press(key,a,0,true),None);
            }
            for bits in 1..16 {assert_eq!(k.press(key,KeyAction::Press,bits,true),None);}
            assert_eq!(k.press(key,KeyAction::Press,0,false),None);
        }
        assert_eq!(k.press("key.keyboard.keypad.enter",KeyAction::Press,0,true),Some(Shortcut::Place));
        assert_eq!(k.press("key.keyboard.t",KeyAction::Press,0,true),None);
    }

    #[test]
    fn native_controls_have_labels_in_both_languages(){
        for data in [include_str!("../assets/finterlab/lang/en_us.json"),include_str!("../assets/finterlab/lang/es_es.json")] {
            let labels:std::collections::BTreeMap<String,String>=serde_json::from_str(data).unwrap();
            for (_,id,_) in KEYS {
                assert!(!labels[&format!("key.finterlab.{id}")].is_empty());
            }
            assert!(!labels["setting.finterlab.ghost_strength"].is_empty());
            assert!(!labels["setting.finterlab.gizmo_size"].is_empty());
        }
    }

    #[test]
    fn reset_respects_conflicts_context_modifiers_and_rebinding(){
        let mut k=keys().bindings.unwrap();
        assert!(k.guide_hints(Language::Spanish).contains("Inicio · Todas"));
        assert!(k.guide_hints(Language::English).contains("Home · All layers"));
        let mut other=mod_api::RegisteredKeyBind::default();
        other.key="key.keyboard.home".into();
        other.context=KeyConflictContext::Gui;
        k.check_external(std::slice::from_ref(&other));
        assert_eq!(k.resolve(&other.key,0),Some(Shortcut::AllLayers));
        other.context=KeyConflictContext::InGame;
        k.check_external(std::slice::from_ref(&other));
        assert!(k.resolve(&other.key,0).is_none());
        assert!(k.warning(Language::English).unwrap().contains("conflict"));
        other.owner=ID.into();
        k.check_external(&[other]);
        assert_eq!(k.resolve("key.keyboard.home",0),Some(Shortcut::AllLayers));
        for key in ["f8","page.up","page.down","v","enter","keypad.enter"] {
            let key=format!("key.keyboard.{key}");
            k.keys[ALL]=(key.clone(),0);
            assert!(k.resolve(&key,0).is_none());
            assert!(k.warning(Language::Spanish).is_some());
            assert!(k.all_layers_label(Language::English).is_none());
        }
        k.keys[ALL]=("key.keyboard.l".into(),2);
        assert_eq!(k.resolve("key.keyboard.home",0),None);
        assert_eq!(k.resolve("key.keyboard.l",2),Some(Shortcut::AllLayers));
        assert_eq!(k.resolve("key.keyboard.l",0),None);
        assert_eq!(k.all_layers_label(Language::English).as_deref(),Some("Ctrl+L"));
        k.keys[ALL]=("key.keyboard.unknown".into(),0);
        assert_eq!(k.all_layers_label(Language::English),None);
    }

    #[test]
    fn smart_toggle_respects_shader_binding_and_reserved_layers(){
        let mut k=keys().bindings.unwrap();
        let mut other=mod_api::RegisteredKeyBind::default();
        other.key="key.keyboard.k".into();
        other.id="horizon.shader_pack".into();
        other.context=KeyConflictContext::InGame;
        k.check_external(std::slice::from_ref(&other));
        assert_eq!(k.smart_label(Language::Spanish).as_deref(),Some("J"));
        k.keys[SMART]=(other.key.clone(),0);
        k.check_external(std::slice::from_ref(&other));
        assert_eq!(k.smart_label(Language::English),None);
        k.keys[SMART].1=2;
        k.check_external(&[other]);
        assert_eq!(k.smart_label(Language::English),None);
        assert_eq!(k.resolve("key.keyboard.home",0),Some(Shortcut::AllLayers));
        k.keys[SMART]=("key.keyboard.page.up".into(),0);
        k.check_external(&[]);
        assert_eq!(k.smart_label(Language::English),None);
        k.keys[SMART]=("key.keyboard.j".into(),2);
        assert_eq!(k.smart_label(Language::English).as_deref(),Some("Ctrl+J"));
    }

    #[test]
    fn conflicting_reset_never_turns_into_a_page_step(){
        for (key,dir) in [("key.keyboard.page.up",1),("key.keyboard.page.down",-1)] {
            let mut keyboard=keys();
            assert_eq!(keyboard.page_step(key,0),Some(dir));
            keyboard.bindings.as_mut().unwrap().keys[ALL]=(key.into(),0);
            assert_eq!(keyboard.press(key,KeyAction::Press,0,true),None);
            assert_eq!(keyboard.page_step(key,0),None);
        }
    }

    #[test]
    fn home_shows_every_layer_without_losing_observations_or_materials(){
        use crate::{blueprint::Blueprint,survival::{Guide,Mark}};
        let mut s=ready();
        let serial=s.serial;
        assert!(!s.shortcut(Shortcut::AllLayers));
        assert_eq!(s.serial,serial);
        s.set_survival(true);
        s.keys=keys();
        let clip=Blueprint::new([2,2,1],vec!["minecraft:stone".into()],vec![1;4]).unwrap();
        let mut g=Guide::new(std::sync::Arc::new(clip),[0,64,0],(-64,384)).unwrap();
        g.scan(|p,_|match p { [0,64,0]=>Mark::Done,[1,64,0]=>Mark::Wrong,_=>Mark::Missing });
        let before=(g.total,g.stock.all.clone(),g.view.marks.clone());
        s.guide=Some(g);
        s.layer(1).unwrap();
        s.navigate(1).unwrap();
        let action=s.keys.press("key.keyboard.home",KeyAction::Press,0,true).unwrap();
        assert!(!s.shortcut(action));
        let g=s.guide.as_ref().unwrap();
        assert!(g.view.layer.is_none() && g.view.selected.is_none());
        assert_eq!((g.current(),g.stock.all.clone(),g.view.marks.clone()),before);
        assert!(s.navigate(1).is_ok());
        assert!(s.prepare(Operation::Place).is_err());
    }

    #[test]
    fn history_ignores_chat_repeats_and_unmodified_letters() {
        for (key,op) in [("key.keyboard.z",Shortcut::Undo),("key.keyboard.y",Shortcut::Redo)] {
            let mut k=keys();
            for mods in 0..16 {
                assert_eq!(k.press(key,KeyAction::Press,mods,true),(mods==2).then_some(op));
            }
            assert_eq!(k.press(key,KeyAction::Repeat,2,true),None);
            assert_eq!(k.press(key,KeyAction::Release,2,true),None);
            assert_eq!(k.press(key,KeyAction::Press,2,false),None);
            k.suspend();
            assert_eq!(k.press(key,KeyAction::Press,2,true),None);
        }
    }

    #[test]
    fn submitting_chat_cannot_place_even_if_playing_again_by_input_key() {
        let mut k=keys();
        k.suspend();
        assert_eq!(k.press("key.keyboard.enter",KeyAction::Press,0,true),None);
        let k=keys();
        assert_eq!(k.press("key.keyboard.enter",KeyAction::Repeat,0,true),None);
        assert_eq!(k.press("key.keyboard.enter",KeyAction::Press,0,true),Some(Shortcut::Place));
    }

    #[test]
    fn remaps_are_respected_and_duplicate_assignments_do_nothing() {
        let mut k=keys().bindings.unwrap();
        k.keys[2]=("key.keyboard.p".into(),2);
        assert_eq!(k.resolve("key.keyboard.enter",0),None);
        assert_eq!(k.resolve("key.keyboard.p",0),None);
        assert_eq!(k.resolve("key.keyboard.p",2),Some(Shortcut::Place));
        assert!(k.hints(Language::Spanish,false).contains("Ctrl+P"));
        k.keys[2]=k.keys[1].clone();
        assert_eq!(k.resolve("key.keyboard.v",0),None);
        assert!(k.hints(Language::Spanish,false).contains("V repetido"));
    }

    #[test]
    fn guide_keys_use_applied_bindings_and_language_without_changing_actions() {
        let mut keyboard=keys();
        let mut k=keyboard.bindings.take().unwrap();
        k.keys[1]=("key.keyboard.m".into(),2);
        keyboard.configure(k.clone(),Language::English,true);
        assert!(keyboard.guide_hints.as_deref().unwrap().contains("Ctrl+M · Move"));
        assert!(keyboard.hints.as_deref().unwrap().contains("Enter Pin guide"));
        assert_eq!(keyboard.press("key.keyboard.m",KeyAction::Press,2,true),Some(Shortcut::Move));
        keyboard.configure(k.clone(),Language::Spanish,false);
        assert!(keyboard.hints.as_deref().unwrap().contains("Enter Colocar"));
        k.keys[1]=("key.keyboard.unknown".into(),0);
        assert!(!k.guide_hints(Language::English).contains("Move"));
        keyboard.suspend();
        assert!(keyboard.hints.is_none() && keyboard.guide_hints.is_none());
    }

    #[test]
    fn warnings_respect_modifiers_unbound_keys_and_keypad_aliases(){
        let mut k=keys().bindings.unwrap();
        assert!(k.warning(Language::Spanish).is_none());
        k.keys[0]=("key.keyboard.keypad.enter".into(),2);
        assert!(k.warning(Language::English).is_none());
        k.keys[0].1=0;
        assert!(k.warning(Language::English).unwrap().contains("Num Enter conflict"));
        assert_eq!(k.resolve("key.keyboard.enter",0),Some(Shortcut::Place));
        assert_eq!(k.resolve("key.keyboard.keypad.enter",0),None);
        k.keys[0]=("key.keyboard.f8".into(),0);
        assert!(k.warning(Language::Spanish).unwrap().contains("F8"));
        k.keys[0]=("key.keyboard.unknown".into(),0);
        k.keys[1]=k.keys[0].clone();
        assert!(k.warning(Language::Spanish).is_none());
    }

    #[test]
    fn switching_tools_preserves_transformed_pose_and_obstacle() {
        let mut s=ready();
        s.command(Action::Turn(1,1));
        s.command(Action::Flip(0));
        s.report.frames=1;
        s.report.copies=s.expected();
        s.blocked=Some([18,-52,-10]);
        let pose=s.scene.unwrap().pose();
        for _ in 0..3 {
            assert!(!s.shortcut(Shortcut::Rings));assert_eq!(s.mode,Some(Mode::Rings(None)));
            assert!(!s.shortcut(Shortcut::Move));assert_eq!(s.mode,Some(Mode::All));
            assert_eq!(s.scene.unwrap().pose(),pose);
            assert_eq!(s.blocked,Some([18,-52,-10]));
        }
        assert!(s.shortcut(Shortcut::Place));
        assert_eq!(s.prepare(Operation::Place).unwrap().0,pose);
    }
    #[test]
    fn enter_requires_visible_complete_preview_and_released_handle() {
        let mut s=ready();
        s.mode=Some(Mode::Selection);
        for (key,_,_) in KEYS {assert!(!s.shortcut(key));}
        assert_eq!(s.mode,Some(Mode::Selection));
        s.mode=Some(Mode::Gizmo);
        assert!(!s.shortcut(Shortcut::Place));
        s.shortcut(Shortcut::Move);
        assert!(s.prepare(Operation::Place).is_err());
        let scene=s.scene.as_mut().unwrap();
        let from=crate::scene::shift(scene.pivot(),2,9.);
        scene.track(Ray::new(from,[2.,0.,-9.]).unwrap());
        assert!(scene.press());
        assert!(!s.shortcut(Shortcut::Rings));
        assert!(!s.shortcut(Shortcut::Place));
        assert_eq!(s.mode,Some(Mode::All));
        s.clear();
        assert!(!s.shortcut(Shortcut::Place));
    }
}
