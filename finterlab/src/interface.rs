//! Horizon owns the preferences. During a drag only the preview changes;
//! commit the normalized position once on release.
use crate::{lang::Language, panel::*, shelf::{ID,Rect}};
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
}
impl Default for Preferences {
    fn default()->Self {
        Self{enabled:true,compact:false,corner:0,position:[50,0],hud:100,menu:100,locale:0,notices:true}
    }
}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub enum Edit { Toggle, Compact, Corner, Position, Hud(i8), Menu(i8), ResetHud, Language, Notices, ResetGeneral }

pub fn register(r:&mut dyn mod_api::Registrar) {
    let label=|id:&str|format!("setting.finterlab.{id}");
    for (key,value) in [("ui_enabled",true),("ui_compact",false),("ui_notices",true)] {
        let _=r.register_setting(SettingSpec::toggle(key,label(key),value));
    }
    for (key,min,max,step,value) in [("ui_hud",60.,140.,10.,100.),("ui_menu",60.,140.,10.,100.),
        ("ui_x",0.,100.,1.,50.),("ui_y",0.,100.,1.,0.)] {
        let _=r.register_setting(SettingSpec::range(key,label(key),min,max,step,value));
    }
    let _=r.register_setting(SettingSpec::choice("ui_corner",label("ui_corner"),
        ["tl","tr","bl","br","custom"].map(label),0));
    let _=r.register_setting(SettingSpec::choice("ui_locale",label("ui_locale"),
        ["auto","spanish","english"].map(label),0));
}
impl Preferences {
    pub fn read(host:&dyn ClientHost)->Self {
        let range=|key,min,max,default|host.setting_f64(key).filter(|n|n.is_finite())
            .map_or(default,|n|n.round().clamp(min,max) as u8);
        Self {
            enabled:host.setting_bool("ui_enabled").unwrap_or(true),
            compact:host.setting_bool("ui_compact").unwrap_or(false),
            corner:host.setting_choice("ui_corner").filter(|&i|i<=4).unwrap_or_default() as u8,
            position:[range("ui_x",0.,100.,50),range("ui_y",0.,100.,0)],
            hud:range("ui_hud",60.,140.,100),menu:range("ui_menu",60.,140.,100),
            locale:host.setting_choice("ui_locale").filter(|&i|i<=2).unwrap_or_default() as u8,
            notices:host.setting_bool("ui_notices").unwrap_or(true),
        }
    }
    pub fn change(&mut self,edit:Edit) {
        match edit {
            Edit::Toggle=>self.enabled=!self.enabled,
            Edit::Compact=>self.compact=!self.compact,
            Edit::Corner=>self.corner=(self.corner+1)%5,
            Edit::Position=>self.corner=4,
            Edit::Hud(step)=>self.hud=self.hud.saturating_add_signed(step).clamp(60,140),
            Edit::Menu(step)=>self.menu=self.menu.saturating_add_signed(step).clamp(60,140),
            Edit::ResetHud=>{self.hud=100;self.position=[50,0];self.corner=0;}
            Edit::Language=>self.locale=(self.locale+1)%3,
            Edit::Notices=>self.notices=!self.notices,
            Edit::ResetGeneral=>{self.locale=0;self.notices=true;self.menu=100;}
        }
    }
    fn entries(self)->[(&'static str,String);9] {
        [("ui_enabled",self.enabled.to_string()),("ui_compact",self.compact.to_string()),
         ("ui_corner",self.corner.to_string()),("ui_x",self.position[0].to_string()),("ui_y",self.position[1].to_string()),
         ("ui_hud",self.hud.to_string()),("ui_menu",self.menu.to_string()),
         ("ui_locale",self.locale.to_string()),("ui_notices",self.notices.to_string())]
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
            _=>l.text("Personalizada","Custom"),
        }
    }
    pub fn anchor(self)->[u8;2] {
        match self.corner {0=>[0,0],1=>[100,0],2=>[0,100],3=>[100,100],_=>self.position}
    }
    pub fn bounds(self,[x,y,w,h]:Rect,[width,height]:[f32;2])->Rect {
        let [a,b]=self.anchor().map(|p|p.min(100) as f32/100.);
        let (width,height)=(width.min(w),height.min(h));
        [x+(w-width)*a,y+(h-height)*b,width,height]
    }
    pub fn draw(self,d:&mut dyn DrawContext,lines:&[(&str,u32)],progress:Option<f32>,positioned:bool) {
        let [sw,sh]=d.size();
        if sw<16. || sh<16. || lines.is_empty(){return;}
        let height=lines.len() as f32*12.+if progress.is_some(){10.}else{6.};
        let scale=(self.hud as f32/100.).min((sh-8.)/height).min((sw-8.)/16.);
        let width=lines.iter().map(|(s,_)|d.text_width(s)).fold(0.,f32::max)+14.;
        let r=self.bounds([4.,4.,sw-8.,sh-8.],[width*scale,height*scale]);
        let [x,y,w,h]=r;
        d.fill(r,0xee141820);
        d.fill([x,y,2.*scale,h],LILAC);
        for (i,&(line,tint)) in lines.iter().enumerate(){
            let s=crate::guide::fit(line,positioned && i==1,w/scale-13.,|v|d.text_width(v));
            d.text_scaled(&s,[x+7.*scale,y+(5.+12.*i as f32)*scale],tint,true,scale);
        }
        if let Some(value)=progress {
            bar(d,[x+4.*scale,y+h-5.*scale,w-8.*scale,3.*scale],value,GREEN);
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
