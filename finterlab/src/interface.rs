//! Horizon owns the preferences. During a drag only the preview changes;
//! commit the normalized position once on release.
use crate::{lang::Language, panel::*, shelf::{ID,Rect,Page}};
use mod_api::{ClientHost,DrawContext,SettingSpec};

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub struct Preferences {
    pub enabled:bool,
    pub compact:bool,
    pub corner:u8,
    pub position:[u8;2],
    pub hud:u8,
    pub menu:u8,
    pub locale:u8,
    pub notices:bool,
    pub right:bool,
    pub icons:bool,
    pub remember:bool,
    pub first:u8,
    pub last:u8,
    pub order:[u8;8],
    pub alpha:u8,
    pub show:[bool;7],
}
const FIELDS:[&str;7]=["hud_size","hud_turn","hud_layer","hud_count","hud_progress","hud_keys","hud_notices"];
const ORDER:[u8;8]=[0,1,2,3,4,5,6,7];
fn encode(order:[u8;8])->u32 {order.into_iter().fold(0,|n,i|n*8+u32::from(i))}
fn decode(n:u32)->[u8;8]{
    let order=std::array::from_fn(|i|((n>>(3*(7-i)))&7) as u8);
    let mut check=order;
    check.sort_unstable();
    if check==ORDER {order}else{ORDER}
}
impl Default for Preferences {
    fn default()->Self {
        Self{enabled:true,compact:false,corner:5,position:[50,0],hud:100,menu:100,locale:0,notices:true,
            right:false,icons:false,remember:false,first:0,last:0,order:ORDER,alpha:80,show:[true;7]}
    }
}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub enum Edit { Toggle, Compact, Corner, Position, Hud(i8), Menu(i8), ResetHud, Language, Notices, ResetGeneral,
    Side,Icons,Remember,First,Shift(usize,i8),Alpha(i8),Field(usize) }

pub fn register(r:&mut dyn mod_api::Registrar) {
    let label=|id:&str|format!("setting.finterlab.{id}");
    for (key,value) in [("ui_enabled",true),("ui_compact",false),("ui_notices",true),
        ("ui_right",false),("ui_icons",false),("ui_remember",false)].into_iter().chain(FIELDS.map(|k|(k,true))) {
        let _=r.register_setting(SettingSpec::toggle(key,label(key),value));
    }
    for (key,min,max,step,value) in [("ui_hud",60.,140.,1.,100.),("ui_menu",60.,140.,1.,100.),
        ("ui_x",0.,100.,1.,50.),("ui_y",0.,100.,1.,0.),("hud_alpha",0.,100.,1.,80.),
        ("ui_first",0.,7.,1.,0.),("ui_last",0.,7.,1.,0.),("ui_order",0.,16777215.,1.,f64::from(encode(ORDER)))] {
        let _=r.register_setting(SettingSpec::range(key,label(key),min,max,step,value));
    }
    let _=r.register_setting(SettingSpec::choice("ui_corner",label("ui_corner"),
        ["tl","tr","bl","br","custom","center"].map(label),5));
    let _=r.register_setting(SettingSpec::choice("ui_locale",label("ui_locale"),
        ["auto","spanish","english"].map(label),0));
}
impl Preferences {
    pub fn background(self)->u32 {0x1e1e1e|((u32::from(self.alpha)*255/100)<<24)}
    pub fn start(self)->Page {Page::NAV[if self.remember {self.last}else{self.first} as usize]}
    pub fn read(host:&dyn ClientHost)->Self {
        let range=|key,min,max,default|host.setting_f64(key).filter(|n|n.is_finite())
            .map_or(default,|n|n.round().clamp(min,max) as u8);
        Self {
            enabled:host.setting_bool("ui_enabled").unwrap_or(true),
            compact:host.setting_bool("ui_compact").unwrap_or(false),
            corner:host.setting_choice("ui_corner").filter(|&i|i<=5).unwrap_or(5) as u8,
            position:[range("ui_x",0.,100.,50),range("ui_y",0.,100.,0)],
            hud:range("ui_hud",60.,140.,100),menu:range("ui_menu",60.,140.,100),
            locale:host.setting_choice("ui_locale").filter(|&i|i<=2).unwrap_or_default() as u8,
            notices:host.setting_bool("ui_notices").unwrap_or(true),
            right:host.setting_bool("ui_right").unwrap_or(false),icons:host.setting_bool("ui_icons").unwrap_or(false),
            remember:host.setting_bool("ui_remember").unwrap_or(false),
            first:range("ui_first",0.,7.,0),last:range("ui_last",0.,7.,0),
            order:host.setting_f64("ui_order").filter(|v|v.is_finite() && (0.0..=16777215.).contains(v))
                .map_or(ORDER,|v|decode(v.round() as u32)),
            alpha:range("hud_alpha",0.,100.,80),show:FIELDS.map(|k|host.setting_bool(k).unwrap_or(true)),
        }
    }
    pub fn change(&mut self,edit:Edit) {
        match edit {
            Edit::Toggle=>self.enabled=!self.enabled,
            Edit::Compact=>self.compact=!self.compact,
            Edit::Corner=>self.corner=(self.corner+1)%6,
            Edit::Side=>self.right=!self.right,
            Edit::Icons=>self.icons=!self.icons,
            Edit::Remember=>self.remember=!self.remember,
            Edit::First=>self.first=(self.first+1)%8,
            Edit::Shift(i,step)=>{
                let j=i.saturating_add_signed(step.into());
                if i<8 && j<8 {self.order.swap(i,j);}
            }
            Edit::Alpha(step)=>self.alpha=self.alpha.saturating_add_signed(step).min(100),
            Edit::Field(i)=>if let Some(v)=self.show.get_mut(i){*v=!*v;},
            Edit::Position=>self.corner=4,
            Edit::Hud(step)=>self.hud=self.hud.saturating_add_signed(step).clamp(60,140),
            Edit::Menu(step)=>self.menu=self.menu.saturating_add_signed(step).clamp(60,140),
            Edit::ResetHud=>{self.hud=100;self.position=[50,0];self.corner=5;self.compact=false;
                self.enabled=true;self.show=[true;7];self.alpha=80;}
            Edit::Language=>self.locale=(self.locale+1)%3,
            Edit::Notices=>self.notices=!self.notices,
            Edit::ResetGeneral=>{self.locale=0;self.notices=true;self.menu=100;self.right=false;self.icons=false;
                self.remember=false;self.order=ORDER;self.first=0;self.last=0;}
        }
    }
    fn entries(self)->impl Iterator<Item=(&'static str,String)> {
        [("ui_enabled",self.enabled.to_string()),("ui_compact",self.compact.to_string()),
         ("ui_corner",self.corner.to_string()),("ui_x",self.position[0].to_string()),("ui_y",self.position[1].to_string()),
         ("ui_hud",self.hud.to_string()),("ui_menu",self.menu.to_string()),
         ("ui_locale",self.locale.to_string()),("ui_notices",self.notices.to_string()),
         ("ui_right",self.right.to_string()),("ui_icons",self.icons.to_string()),("ui_remember",self.remember.to_string()),
         ("ui_first",self.first.to_string()),("ui_last",self.last.to_string()),("ui_order",encode(self.order).to_string()),
         ("hud_alpha",self.alpha.to_string())].into_iter().chain(FIELDS.into_iter().zip(self.show.map(|v|v.to_string())))
    }
    pub fn save(self,host:&dyn ClientHost,previous:Self)->Self {
        for ((key,value),(_,old)) in self.entries().into_iter().zip(previous.entries()) {
            if value!=old {host.set_setting(ID,key,&value);}
        }
        Self::read(host)
    }
    pub fn name(self,l:Language)->&'static str {
        match self.corner {
            0=>l.text("Superior izquierda","Top left"),1=>l.text("Superior derecha","Top right"),
            2=>l.text("Inferior izquierda","Bottom left"),3=>l.text("Inferior derecha","Bottom right"),
            5=>l.text("Superior centro","Top center"),
            _=>l.text("Personalizada","Custom"),
        }
    }
    pub fn anchor(self)->[u8;2] {
        match self.corner {0=>[0,0],1=>[100,0],2=>[0,100],3=>[100,100],5=>[50,0],_=>self.position}
    }
    pub fn bounds(self,[x,y,w,h]:Rect,[width,height]:[f32;2])->Rect {
        let [a,b]=self.anchor().map(|p|p.min(100) as f32/100.);
        let (width,height)=(width.min(w),height.min(h));
        [x+(w-width)*a,y+(h-height)*b,width,height]
    }
    pub fn draw(self,d:&mut dyn DrawContext,lines:&[(&str,u32)],progress:Option<f32>,keys:Option<&crate::shortcuts::Hints>) {
        let [sw,sh]=d.size();
        if sw<16. || sh<16. || lines.is_empty(){return;}
        let keys=keys.filter(|k|self.show[5] && (!k.items.is_empty() || k.warning.is_some()));
        let warning=keys.and_then(|k|k.warning.as_deref()).filter(|_|self.show[6]);
        let progress=progress.filter(|_|self.show[4]);
        let height=lines.len() as f32*12.+if progress.is_some(){10.}else{6.}+if keys.is_some(){16.}else{0.};
        let scale=(self.hud as f32/100.).min((sh-8.)/height).min((sw-8.)/16.);
        let mut key_width=warning.map_or(0.,|s|d.text_width(s));
        let mut sizes=[(0.,0.);crate::shortcuts::COUNT];
        if let Some(keys)=keys.filter(|_|warning.is_none()) {
            for (pair,(key,label)) in sizes.iter_mut().zip(&keys.items) {
                let box_w=d.text_width(key)+6.;
                let w=box_w+4.+d.text_width(label);
                if key_width+w+14.>(sw-8.)/scale {break;}
                *pair=(box_w,w);
                key_width+=w+9.;
            }
        }
        let width=lines.iter().map(|(s,_)|d.text_width(s)).fold(key_width,f32::max)+14.;
        let r=self.bounds([4.,4.,sw-8.,sh-8.],[width*scale,height*scale]);
        let [x,y,w,h]=r;
        d.fill(r,self.background());
        d.fill([x,y,2.*scale,h],LILAC);
        for (i,&(line,tint)) in lines.iter().enumerate(){
            let s=crate::guide::fit(line,false,w/scale-13.,|v|d.text_width(v));
            d.text_scaled(&s,[x+7.*scale,y+(5.+12.*i as f32)*scale],tint,false,scale);
        }
        if let Some(warning)=warning {
            let s=crate::guide::fit(warning,false,w/scale-13.,|v|d.text_width(v));
            d.text_scaled(&s,[x+7.*scale,y+20.*scale],GOLD,false,scale);
        }else if let Some(keys)=keys {
            let mut left=x+7.*scale;
            let top=y+17.*scale;
            for ((bw,group),(key,action)) in sizes.into_iter().zip(&keys.items){
                if bw==0. {break;}
                d.fill([left,top,bw*scale,13.*scale],BLUE);
                d.fill([left+scale,top+scale,(bw-2.)*scale,11.*scale],TILE);
                d.text_scaled(key,[left+3.*scale,top+3.*scale],PAPER,false,scale);
                d.text_scaled(action,[left+(bw+4.)*scale,top+3.*scale],PAPER,false,scale);
                left+=(group+9.)*scale;
            }
        }
        if let Some(value)=progress {
            bar(d,[x+4.*scale,y+h-5.*scale,w-8.*scale,3.*scale],value,BLUE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::prelude::ConfigHost;
    use std::{cell::RefCell,collections::BTreeMap};

    #[derive(Default)]
    struct Store(RefCell<BTreeMap<String,String>>);
    impl mod_api::Host for Store {}
    mod_api::impl_host_areas!(Store,except(config));
    impl mod_api::ClientHost for Store {}
    mod_api::impl_client_host_areas!(Store,except(config));
    impl mod_api::prelude::ConfigHost for Store {
        fn set_setting(&self,id:&str,key:&str,value:&str) {
            assert_eq!(id,ID);
            self.0.borrow_mut().insert(key.into(),value.into());
        }
    }
    impl mod_api::prelude::ConfigClientHost for Store {
        fn setting_bool(&self,key:&str)->Option<bool>{self.0.borrow().get(key)?.parse().ok()}
        fn setting_f64(&self,key:&str)->Option<f64>{self.0.borrow().get(key)?.parse().ok()}
        fn setting_choice(&self,key:&str)->Option<u32>{self.0.borrow().get(key)?.parse().ok()}
    }

    #[test]
    fn sidebar_and_hud_round_trip_without_touching_legacy_corners(){
        let store=Store::default();
        let old=Preferences::read(&store);
        assert_eq!(old.anchor(),[50,0]);
        assert_eq!(old.start(),Page::Builds);
        assert_eq!(Page::NAV,[Page::Builds,Page::Project,Page::Building,Page::Materials,Page::Guide,Page::Hud,Page::Controls,Page::Settings]);
        let mut p=old;
        for edit in [Edit::Side,Edit::Icons,Edit::First,Edit::Shift(2,-1),Edit::Alpha(-28),Edit::Menu(31),Edit::Hud(-33)]{p.change(edit);}
        assert_eq!(p.start(),Page::Project);
        p.change(Edit::Remember);p.last=4;
        for i in 0..7 {p.change(Edit::Field(i));}
        assert_eq!(p.start(),Page::Guide);
        assert_eq!(p.order,[0,2,1,3,4,5,6,7]);
        assert_eq!(p.save(&store,old),p);
        assert_eq!(p.background()>>24,132);
        p.change(Edit::ResetHud);
        assert_eq!(p.show,[true;7]);
        assert_eq!((p.hud,p.menu,p.right,p.icons),(100,131,true,true));
        p.change(Edit::ResetGeneral);assert_eq!(p,old);
        for (corner,point) in [[0,0],[100,0],[0,100],[100,100]].into_iter().enumerate(){
            store.set_setting(ID,"ui_corner",&corner.to_string());
            store.set_setting(ID,"ui_order","777");
            let loaded=Preferences::read(&store);
            assert_eq!(loaded.anchor(),point);assert_eq!(loaded.order,ORDER);
        }
    }
    #[test]
    fn classic_settings_migrate_independently_and_reload_after_unload(){
        let store=Store::default();
        store.set_setting(ID,"render_mode","1");
        store.set_setting(ID,"ui_hud","120");
        store.set_setting(ID,"ui_menu","NaN");
        let mut p=Preferences::read(&store);
        assert_eq!((p.hud,p.menu,p.notices),(120,100,true));
        let old=p;
        p.change(Edit::Menu(-10));
        p.change(Edit::Position);
        p.position=[22,91];
        p.change(Edit::Language);
        p.change(Edit::Notices);
        p.change(Edit::Compact);
        let mut state=crate::State::default();
        state.prefs=p.save(&store,old);
        state.leave_world();
        assert_eq!(Preferences::read(&store),p);
        assert_eq!(store.0.borrow()["render_mode"],"1");
        p.change(Edit::ResetGeneral);
        assert_eq!((p.menu,p.locale,p.notices),(100,0,true));
        assert_eq!((p.hud,p.anchor(),p.compact),(120,[22,91],true));
    }
}
