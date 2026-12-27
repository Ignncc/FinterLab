//! Keyboard shortcuts are armed by a rendered world frame. Horizon can report
//! a key *after* that same key dismissed a screen, including the chat screen.
use mod_api::{ClientHost,KeyAction,KeyRegistration,KeyConflictContext,Registrar};
use crate::{State,scene::Mode,lang::Language,shelf::ID};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Shortcut { Rings, Move, Place, Undo, Redo }
const KEYS:[(Shortcut,&str,&str,&str);5]=[
    (Shortcut::Rings,"rings","key.keyboard.r","Anillos de rotación"),
    (Shortcut::Move,"move","key.keyboard.v","Flechas de movimiento"),
    (Shortcut::Place,"place","key.keyboard.enter","Fijar guía / colocar en creativo"),
    (Shortcut::Undo,"undo","key.keyboard.z","Deshacer"),
    (Shortcut::Redo,"redo","key.keyboard.y","Rehacer"),
];
fn default_mods(action:Shortcut)->u32 {
    if matches!(action,Shortcut::Undo|Shortcut::Redo){2}else{0}
}

pub fn register(r:&mut dyn Registrar) {
    for (action,id,key,label) in KEYS {
        r.register_key_mapping(KeyRegistration::new(id,key).label(label).modifiers(mod_api::ClientModifiers::new(default_mods(action))).context(KeyConflictContext::InGame));
    }
}

#[derive(Clone,Debug)]
pub struct Bindings([(String,u32);5]);
impl Bindings {
    pub fn read(host:&dyn ClientHost)->Self {
        Self(KEYS.map(|(action,id,default,_)|host.mod_key(ID,id)
            .map(|(key,mods)|(key,mods.bits)).unwrap_or_else(||(default.into(),default_mods(action)))))
    }

    fn resolve(&self,key:&str,bits:u32)->Option<Shortcut> {
        if !key.starts_with("key.keyboard.") || key=="key.keyboard.unknown" {return None;}
        let mut found=None;
        for (i,(binding,mods)) in self.0.iter().enumerate() {
            let keypad=KEYS[i].0==Shortcut::Place && binding=="key.keyboard.enter" && key=="key.keyboard.keypad.enter";
            if (binding==key || keypad) && bits==*mods {
                if found.is_some(){return None;}
                found=Some(KEYS[i].0);
            }
        }
        found
    }

    fn label(&self,i:usize)->String {
        let (key,bits)=&self.0[i];
        let key=match key.as_str() {
            "key.keyboard.enter"=>"Enter".to_string(),
            "key.keyboard.keypad.enter"=>"Num Enter".into(),
            "key.keyboard.unknown"=>"–".into(),
            _=>key.strip_prefix("key.keyboard.").unwrap_or(key).to_uppercase(),
        };
        format!("{}{}{}{}",if bits&2!=0{"Ctrl+"}else{""},if bits&1!=0{"Shift+"}else{""},
                if bits&4!=0{"Alt+"}else{""},key)
    }
    pub fn warning(&self,lang:Language)->Option<String>{
        for (i,(key,bits)) in self.0.iter().enumerate(){
            if key=="key.keyboard.f8" && *bits==0 {
                return Some(lang.text("F8 abre la biblioteca · Cambia el atajo en Controles",
                    "F8 opens the library · Change the key in Controls").into());
            }
            if key.starts_with("key.keyboard.") && key!="key.keyboard.unknown" &&
                self.resolve(key,*bits).is_none() {
                return Some(format!("{} {}",self.label(i),lang.text("repetido · Revisa Controles → FinterLab",
                    "conflict · Check Controls → FinterLab")));
            }
        }
        None
    }
    fn hints(&self,lang:Language,survival:bool)->String {
        self.warning(lang).unwrap_or_else(||{
            let action=if survival {lang.text("Fijar guía","Pin guide")}else{lang.text("Colocar","Place")};
            format!("{} {}   ·   {} {}   ·   {} {action}",self.label(0),lang.text("Anillos","Rings"),
                self.label(1),lang.text("Mover","Move"),self.label(2))
        })
    }
    fn guide_hints(&self,lang:Language)->String {
        self.warning(lang).unwrap_or_else(||{
            let mut text=lang.text("Re / Av Pág · Capas    F8 · Materiales","PgUp / PgDn · Layers    F8 · Materials").to_owned();
            if self.0[1].0!="key.keyboard.unknown" {
                text.push_str(&format!("    {} · {}",self.label(1),lang.text("Mover","Move")));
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
            Shortcut::Rings=>Mode::Rings(None),
            Shortcut::Move=>Mode::All,
            Shortcut::Place=>return mode.models(),
            Shortcut::Undo|Shortcut::Redo=>return false,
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
        k.configure(Bindings(KEYS.map(|(op,_,key,_)|(key.to_string(),default_mods(op)))),Language::Spanish,false);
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
    fn default_shortcuts_only_fire_on_fresh_unmodified_gameplay_presses() {
        let k=keys();
        for (op,_,key,_) in KEYS[..3].iter().copied() {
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
        k.0[2]=("key.keyboard.p".into(),2);
        assert_eq!(k.resolve("key.keyboard.enter",0),None);
        assert_eq!(k.resolve("key.keyboard.p",0),None);
        assert_eq!(k.resolve("key.keyboard.p",2),Some(Shortcut::Place));
        assert!(k.hints(Language::Spanish,false).contains("Ctrl+P"));
        k.0[2]=k.0[1].clone();
        assert_eq!(k.resolve("key.keyboard.v",0),None);
        assert!(k.hints(Language::Spanish,false).contains("V repetido"));
    }

    #[test]
    fn guide_keys_use_applied_bindings_and_language_without_changing_actions() {
        let mut keyboard=keys();
        let mut k=keyboard.bindings.take().unwrap();
        k.0[1]=("key.keyboard.m".into(),2);
        keyboard.configure(k.clone(),Language::English,true);
        assert!(keyboard.guide_hints.as_deref().unwrap().contains("Ctrl+M · Move"));
        assert!(keyboard.hints.as_deref().unwrap().contains("Enter Pin guide"));
        assert_eq!(keyboard.press("key.keyboard.m",KeyAction::Press,2,true),Some(Shortcut::Move));
        keyboard.configure(k.clone(),Language::Spanish,false);
        assert!(keyboard.hints.as_deref().unwrap().contains("Enter Colocar"));
        k.0[1]=("key.keyboard.unknown".into(),0);
        assert!(!k.guide_hints(Language::English).contains("Move"));
        keyboard.suspend();
        assert!(keyboard.hints.is_none() && keyboard.guide_hints.is_none());
    }

    #[test]
    fn warnings_respect_modifiers_unbound_keys_and_keypad_aliases(){
        let mut k=keys().bindings.unwrap();
        assert!(k.warning(Language::Spanish).is_none());
        k.0[0]=("key.keyboard.keypad.enter".into(),2);
        assert!(k.warning(Language::English).is_none());
        k.0[0].1=0;
        assert!(k.warning(Language::English).unwrap().contains("Num Enter conflict"));
        assert_eq!(k.resolve("key.keyboard.enter",0),Some(Shortcut::Place));
        assert_eq!(k.resolve("key.keyboard.keypad.enter",0),None);
        k.0[0]=("key.keyboard.f8".into(),0);
        assert!(k.warning(Language::Spanish).unwrap().contains("F8"));
        k.0[0]=("key.keyboard.unknown".into(),0);
        k.0[1]=k.0[0].clone();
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
        for (key,_,_,_) in KEYS {assert!(!s.shortcut(key));}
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
