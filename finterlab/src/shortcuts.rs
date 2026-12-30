//! Keyboard shortcuts are armed by a rendered world frame. Horizon can report
//! a key *after* that same key dismissed a screen, including the chat screen.
use mod_api::{ClientHost,KeyAction,KeyRegistration,KeyConflictContext,Registrar};
use crate::{State,scene::Mode,lang::Language,shelf::ID};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Shortcut { Rings, Move, Place, Undo, Redo, AllLayers, Smart, Outline, Menu, Up, Down }
const KEYS:[(Shortcut,&str,&str);11]=[
    (Shortcut::Rings,"rings","key.keyboard.r"),
    (Shortcut::Move,"move","key.keyboard.v"),
    (Shortcut::Place,"place","key.keyboard.enter"),
    (Shortcut::Undo,"undo","key.keyboard.z"),
    (Shortcut::Redo,"redo","key.keyboard.y"),
    (Shortcut::AllLayers,"all_layers","key.keyboard.home"),
    (Shortcut::Smart,"smart","key.keyboard.j"),
    (Shortcut::Outline,"outline","key.keyboard.o"),
    (Shortcut::Menu,"menu","key.keyboard.f8"),
    (Shortcut::Up,"layer_up","key.keyboard.page.up"),
    (Shortcut::Down,"layer_down","key.keyboard.page.down"),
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
    external:[Option<String>;KEYS.len()],
    keypad_taken:bool,
}
impl Bindings {
    pub fn read(host:&dyn ClientHost)->Self {
        let keys=KEYS.map(|(action,id,default)|host.mod_key(ID,id)
            .map(|(key,mods)|(key,mods.bits)).unwrap_or_else(||(default.into(),default_mods(action))));
        let mut bindings=Self{keys,external:Default::default(),keypad_taken:false};
        // Only refresh on control reactivation or when opening F8, never per tick.
        bindings.check_external(&host.all_keybinds());
        bindings
    }
    fn check_external(&mut self,registered:&[mod_api::RegisteredKeyBind]){
        // c666da0 reports F3 chords (e.g. dumpVersion) with zero modifiers.
        // The Friends default is listed, but play_keys has no O handler in
        // local play. Keep explicit rebindings and other owners authoritative.
        let separate=|b:&mod_api::RegisteredKeyBind|b.owner.is_empty() &&
            ((b.id.starts_with("key.debug.") && !matches!(b.id.as_str(),"key.debug.modifier"|"key.debug.overlay")) ||
            (b.id=="key.friends" && b.key=="key.keyboard.o" && b.key==b.default_key));
        let conflict=|key:&str,bits:u32|{
            registered.iter().find(|b|b.owner!=ID && b.key==key && !separate(b) &&
                (b.modifiers==bits || b.owner.is_empty() && b.id=="horizon.shader_pack") &&
                b.context.conflicts(KeyConflictContext::InGame))
        };
        for (i,(key,bits)) in self.keys.iter().enumerate() {
            self.external[i]=conflict(key,*bits).map(|b|{
                let owner=if !b.owner_title.is_empty(){&b.owner_title}else if !b.owner.is_empty(){&b.owner}else{"Minecraft/Horizon"};
                let action=if b.label.is_empty(){&b.id}else{&b.label};
                format!("{owner}: {action}")
            });
        }
        // Num Enter is an optional alias. Yield it independently of Enter.
        self.keypad_taken=conflict("key.keyboard.keypad.enter",self.keys[Shortcut::Place as usize].1).is_some();
    }
    pub fn label_for(&self,action:Shortcut,lang:Language)->String {
        match action {
            Shortcut::Smart=>self.smart_label(lang),
            Shortcut::Outline=>self.outline_label(lang),
            Shortcut::AllLayers=>self.all_layers_label(lang),
            _=>Some(self.label(action as usize,lang)),
        }.unwrap_or_else(||self.label(action as usize,lang))
    }
    fn available(&self,action:Shortcut,key:&str,bits:u32)->bool {
        if bits>7 || !key.starts_with("key.keyboard.") || matches!(key,"key.keyboard.escape"|"key.keyboard.unknown") {return false;}
        let mut next=self.clone();
        next.keys[action as usize]=(key.into(),bits);
        next.external[action as usize]=None;
        next.keypad_taken=false;
        next.resolve(key,bits)==Some(action) && (action!=Shortcut::Place || key!="key.keyboard.enter" ||
            next.resolve("key.keyboard.keypad.enter",bits)==Some(action))
    }
    pub fn rebind(host:&mut dyn ClientHost,capture:Option<(Shortcut,String,u32)>,l:Language)->Result<(),String> {
        let old=Self::read(host);
        let error=l.text("Horizon rechazó el atajo.","Horizon rejected the shortcut.");
        if let Some((action,key,bits))=capture {
            let mut next=old.clone();
            next.keys[action as usize]=(key.clone(),bits);
            next.check_external(&host.all_keybinds());
            if let Some(other)=&next.external[action as usize] {
                return Err(format!("{} · {} {other}",next.label_for(action,l),l.text("En uso por","Used by")));
            }
            if !old.available(action,&key,bits) {
                return Err(format!("{} · {}",next.label_for(action,l),l.text("Conflicto o tecla reservada","Conflict or reserved key")));
            }
            if !host.set_keybind(ID,KEYS[action as usize].1,&key,bits) {return Err(error.into());}
            if Self::read(host).keys[action as usize]!=(key,bits){return Err(error.into());}
        }else {
            for (i,(action,id,key)) in KEYS.into_iter().enumerate(){
                let mods=default_mods(action);
                if (old.keys[i].0!=key || old.keys[i].1!=mods) && !host.set_keybind(ID,id,key,mods) {return Err(error.into());}
            }
        }
        Ok(())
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
        found.filter(|&action|self.external[action as usize].is_none() &&
            !(action==Shortcut::Place && key=="key.keyboard.keypad.enter" && self.keypad_taken))
    }

    fn label(&self,i:usize,lang:Language)->String {
        let (key,bits)=&self.keys[i];
        let key=match key.as_str() {
            "key.keyboard.enter"=>"Enter".to_string(),
            "key.keyboard.keypad.enter"=>"Num Enter".into(),
            "key.keyboard.page.up"=>lang.text("Re Pág","PgUp").into(),
            "key.keyboard.page.down"=>lang.text("Av Pág","PgDn").into(),
            "key.keyboard.home"=>lang.text("Inicio","Home").into(),
            "key.keyboard.unknown"=>"–".into(),
            _=>key.strip_prefix("key.keyboard.").unwrap_or(key).to_uppercase(),
        };
        format!("{}{}{}{}",if bits&2!=0{"Ctrl+"}else{""},if bits&1!=0{"Shift+"}else{""},
                if bits&4!=0{"Alt+"}else{""},key)
    }
    pub fn warning(&self,lang:Language)->Option<String>{
        self.warning_for(lang,None)
    }
    fn warning_for(&self,lang:Language,survival:Option<bool>)->Option<String>{
        for (i,(key,bits)) in self.keys.iter().enumerate(){
            match (survival,KEYS[i].0) {
                (Some(true),Shortcut::Undo|Shortcut::Redo) |
                (Some(false),Shortcut::Smart|Shortcut::Up|Shortcut::Down|Shortcut::AllLayers)=>continue,
                _=>{}
            }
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
            if !key.starts_with("key.keyboard.") || key=="key.keyboard.unknown" {continue;}
            if let Some(other)=&self.external[i] {
                return Some(format!("{} {} {other}",self.label(i,lang),lang.text("en conflicto con","conflict with")));
            }
            if self.resolve(key,*bits).is_none() {
                let ids=KEYS.iter().enumerate().filter_map(|(j,(action,id,_))|{
                    let (k,m)=&self.keys[j];
                    (*bits==*m && (k==key || *action==Shortcut::Place && k=="key.keyboard.enter"
                        && key=="key.keyboard.keypad.enter")).then_some(*id)
                }).collect::<Vec<_>>().join(" / ");
                return Some(format!("{} {} · FinterLab: {ids}",self.label(i,lang),lang.text("repetido","conflict")));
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
        self.warning_for(lang,Some(survival)).unwrap_or_else(||{
            let action=if survival {lang.text("Fijar guía","Pin guide")}else{lang.text("Colocar","Place")};
            format!("{} {}   ·   {} {}   ·   {} {action}",self.label(0,lang),lang.text("Anillos","Rings"),
                self.label(1,lang),lang.text("Mover","Move"),self.label(2,lang))
        })
    }
    fn guide_hints(&self,lang:Language)->String {
        self.warning_for(lang,Some(true)).unwrap_or_else(||{
            let mut text=String::new();
            if let Some(key)=self.all_layers_label(lang){
                text.push_str(&format!("{key} · {}    ",lang.text("Todas","All layers")));
            }
            text.push_str(&format!("{}/{} · {}    {} · {}",self.label_for(Shortcut::Up,lang),self.label_for(Shortcut::Down,lang),
                lang.text("Capas","Layers"),self.label_for(Shortcut::Menu,lang),lang.text("Materiales","Materials")));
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
        if !self.armed {return None;}
        match self.bindings.as_ref()?.resolve(key,bits)? {
            Shortcut::Up=>Some(1),Shortcut::Down=>Some(-1),_=>None,
        }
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
            Shortcut::Undo|Shortcut::Redo|Shortcut::Smart|Shortcut::Outline|Shortcut::Menu|Shortcut::Up|Shortcut::Down=>return false,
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
        k.configure(Bindings{keys,external:Default::default(),keypad_taken:false},Language::Spanish,false);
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
    fn vanilla_debug_chords_and_friends_default_do_not_shadow_local_controls(){
        let mut b=keys().bindings.unwrap();
        let binding=|id:&str,key:&str|{
            let mut v=mod_api::RegisteredKeyBind::default();
            v.id=id.into();v.key=format!("key.keyboard.{key}");v.default_key=v.key.clone();v
        };
        let mut rows=[binding("key.debug.dumpVersion","v"),binding("key.friends","o"),binding("key.debug.modifier","f3")];
        b.check_external(&rows);
        assert_eq!(b.resolve("key.keyboard.v",0),Some(Shortcut::Move));
        assert_eq!(b.resolve("key.keyboard.o",0),Some(Shortcut::Outline));
        rows[1].key="key.keyboard.r".into();
        b.check_external(&rows);
        assert_eq!(b.resolve("key.keyboard.r",0),None);
        assert!(b.warning(Language::Spanish).unwrap().contains("key.friends"));
    }
    #[test]
    fn rings_conflict_has_a_source_and_never_rewrites_the_saved_key(){
        let mut b=keys().bindings.unwrap();
        let saved=b.keys.clone();
        let mut row=mod_api::RegisteredKeyBind::default();
        row.owner=ID.into();
        row.id="rings".into();
        row.key="key.keyboard.r".into();
        row.context=KeyConflictContext::InGame;
        b.check_external(&[row.clone(),row.clone()]);
        assert!(b.warning(Language::Spanish).is_none());
        row.owner="inventory".into();
        row.context=KeyConflictContext::Gui;
        b.check_external(&[row.clone()]);
        assert_eq!(b.resolve(&row.key,0),Some(Shortcut::Rings));
        row.owner.clear();
        row.owner_title="Minecraft".into();
        row.label="Sprint".into();
        row.context=KeyConflictContext::Universal;
        b.check_external(&[row.clone()]);
        assert_eq!(b.resolve(&row.key,0),None);
        assert_eq!(b.warning(Language::Spanish).unwrap(),"R en conflicto con Minecraft: Sprint");
        assert_eq!(b.keys,saved);
        row.key="key.keyboard.j".into();
        b.check_external(&[row.clone()]);
        assert!(!b.hints(Language::English,false).contains("Sprint"));
        assert!(b.hints(Language::English,true).contains("Sprint"));
        row.key="key.keyboard.keypad.enter".into();
        b.check_external(&[row]);
        assert!(b.resolve("key.keyboard.keypad.enter",0).is_none());
        assert_eq!(b.resolve("key.keyboard.enter",0),Some(Shortcut::Place));
        b.keys[1]=b.keys[0].clone();
        assert!(b.warning(Language::Spanish).unwrap().contains("rings / move"));
    }
    #[test]
    fn classic_capture_conflicts_escape_and_shared_labels(){
        use crate::shelf::{Click,Page,Panel};
        let mut p=Panel::default();
        let mut b=keys().bindings.unwrap();
        p.queue(Click::Capture(Shortcut::Move));
        p.key_event("key.keyboard.left.shift",1,false);
        assert_eq!(p.capture,Some(Shortcut::Move));
        p.key_event("key.keyboard.escape",0,false);
        assert!(p.binding.is_none() && p.capture.is_none());
        for key in ["r","page.up","f8","keypad.enter","enter","unknown"] {
            assert!(!b.available(Shortcut::Move,&format!("key.keyboard.{key}"),0));
        }
        p.queue(Click::Capture(Shortcut::Move));
        p.key_event("key.keyboard.m",3,false);
        let (action,key,bits)=p.binding.take().unwrap();
        assert!(b.available(action,&key,bits));
        b.keys[action as usize]=(key,bits);
        assert_eq!(b.resolve("key.keyboard.m",3),Some(Shortcut::Move));
        assert_eq!(b.resolve("key.keyboard.v",0),None);
        p.bindings=Some(b.into());
        p.pending=None;
        for page in [Page::Guide,Page::Controls] {
            p.queue(Click::Tab(page));
            assert_eq!(p.shortcut(Shortcut::Move),"Ctrl+Shift+M");
        }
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
