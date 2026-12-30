// Additional in-memory client checks. Append to the candidate's lib.rs in an
// isolated copy (see docs/validacion-0.9.9-beta.2.1.md). No live world or files.
#[cfg(test)]
mod interface_checks {
    use crate::{interface::Preferences,lang::Language,panel,shelf::{Click,Order,Page,Panel,Rect},survival::Material};
    use mod_api::{ConfigEntry,ConfigFileError,ConfigFiles,ConfigPath,ConfigStat,DrawContext};
    use std::sync::{Arc,Mutex};

    struct Files(Mutex<Vec<u8>>);
    static DATA:Files=Files(Mutex::new(Vec::new()));
    impl ConfigFiles for Files {
        fn read(&self,_:&ConfigPath)->Result<Vec<u8>,ConfigFileError>{unreachable!()}
        fn write(&self,path:&ConfigPath,bytes:&[u8])->Result<(),ConfigFileError>{
            assert_eq!(path.as_str(),"FinterLab-materials.tsv");
            *self.0.lock().unwrap()=bytes.to_vec();
            Ok(())
        }
        fn list(&self,_:&ConfigPath,_:Option<&str>,_:u32)->Result<Vec<ConfigEntry>,ConfigFileError>{unreachable!()}
        fn stat(&self,_:&ConfigPath)->Result<Option<ConfigStat>,ConfigFileError>{unreachable!()}
        fn delete(&self,_:&ConfigPath)->Result<(),ConfigFileError>{unreachable!()}
    }
    struct Client;
    impl mod_api::Host for Client {}
    mod_api::impl_host_areas!(Client,except(config));
    impl mod_api::prelude::ConfigHost for Client {
        fn data_files(&self)->&'static dyn ConfigFiles {&DATA}
    }
    impl mod_api::ClientHost for Client {}
    mod_api::impl_client_host_areas!(Client);

    #[test]
    fn tsv_includes_all_filtered_pages_in_name_order(){
        let mut p=Panel::default();
        p.rows=2;
        p.supplies=Arc::new(["red_z","blue","red_a","red_b"].map(|name|
            Material{id:format!("minecraft:{name}"),total:82,placed:5,need:77,have:Some(3)}).to_vec());
        p.mat_query="red".into();
        p.filter_materials();
        for lang in [Language::English,Language::Spanish] {
            p.lang=lang;
            p.export_materials(&Client).unwrap();
            let bytes=DATA.0.lock().unwrap();
            let mut lines=std::str::from_utf8(&bytes).unwrap().lines();
            assert!(lines.next().unwrap().contains(lang.text("Falta","Missing")));
            for suffix in ["a","b","z"] {
                let line=lines.next().unwrap();
                assert!(line.ends_with(&format!("\tminecraft:red_{suffix}\t82\t5\t77\t3\t74\t")));
            }
            assert!(lines.next().is_none());
        }
    }

    #[derive(Default)]
    struct Screen {text:Vec<(String,[f32;2])>,rects:Vec<Rect>}
    impl DrawContext for Screen {
        fn size(&self)->[f32;2]{[482.,270.]}
        fn fill(&mut self,r:Rect,_:u32){self.rects.push(r);}
        fn text_width(&self,s:&str)->f32{s.chars().count() as f32*6.}
        fn text(&mut self,s:&str,p:[f32;2],_:u32,_:bool){self.text.push((s.into(),p));}
        fn text_scaled(&mut self,s:&str,p:[f32;2],c:u32,b:bool,_:f32){self.text(s,p,c,b);}
        fn quad(&mut self,_:[[f32;2];4],_:u32){}
    }
    fn middle(p:&Panel,c:Click)->[f32;2]{
        let [x,y,w,h]=p.targets.iter().find(|(_,a)|*a==c).unwrap().0;
        [x+w/2.,y+h/2.]
    }
    #[test]
    fn order_menu_and_scrolled_key_tooltips_follow_actual_screen_hits(){
        for menu in 60..=140 {
            let mut p=Panel::default();
            p.prefs.menu=menu;
            let mut d=Screen::default();
            let draw=|p:&mut Panel,d:&mut Screen|{
                (p.targets,p.rows,_)=panel::paint(d,[0.;2],p,|_,_,_,_|false);
            };
            draw(&mut p,&mut d);
            p.click(middle(&p,Click::ChooseOrder));
            draw(&mut p,&mut d);
            assert!(p.targets.iter().all(|(_,action)|matches!(action,Click::SetOrder(_))));
            p.click(middle(&p,Click::SetOrder(Order::Recent)));
            assert_eq!(p.order,Order::Recent);
            p.queue(Click::Tab(Page::Controls));
            draw(&mut p,&mut d);
            p.queue(Click::Scroll(1));
            draw(&mut p,&mut d);
            let action=Click::Capture(p.key_list().nth(p.key_offset).unwrap());
            let mouse=middle(&p,action);
            d.rects.clear();
            p.hover=crate::tips::draw(&mut d,&p,&p.targets,mouse,100);
            p.hover=crate::tips::draw(&mut d,&p,&p.targets,mouse,449);
            assert!(d.rects.is_empty());
            p.hover=crate::tips::draw(&mut d,&p,&p.targets,mouse,450);
            let [x,y,w,h]=d.rects[0];
            assert!(x>=0. && x+w<=482. && y>=0. && y+h<=270.);
            assert!(!crate::shelf::inside(d.rects[0],mouse));
            assert!((mouse[0]-mouse[0].clamp(x,x+w)).abs()<=8.01);
            assert!((mouse[1]-mouse[1].clamp(y,y+h)).abs()<=8.01);
            p.click(mouse);
            assert_eq!(p.capture.map(Click::Capture),Some(action));
        }
    }
    #[test]
    fn two_hud_rows_follow_visibility_and_position(){
        let keys=crate::shortcuts::Hints{items:vec![("Ctrl+M".into(),"Move"),("O".into(),"Outline")],warning:None};
        for hud in 60..=140 {
            for visible in [false,true] {
                let mut prefs=Preferences{hud,..Default::default()};
                prefs.show[5]=visible;
                let mut d=Screen::default();
                prefs.draw(&mut d,&[("8×8×8 · Y90°",panel::PAPER)],Some(0.6),Some(&keys));
                let [x,y,w,h]=d.rects[0];
                assert!((x+w/2.-241.).abs()<0.01 && y==4.);
                assert_eq!(d.text.len(),if visible {5}else{1});
                for (i,(s,[a,b])) in d.text.iter().enumerate(){
                    assert!(*a>=x && a+d.text_width(s)*hud as f32/100.<=x+w);
                    assert!(*b>=y && b+8.*hud as f32/100.<=y+h);
                    if i>0 {assert!(*b>d.text[0].1[1]);}
                }
            }
        }
    }
}
