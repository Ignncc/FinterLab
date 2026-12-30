//! The scene API accepts block states and textured faces, but cannot submit
//! vanilla's live chest renderer. Share the closed standalone model with F8.
use crate::{scene::Pos, survival::prop};
use mod_api::{SceneTexturedQuad, SCENE_MAX_TEXTURED_QUADS};
use std::sync::OnceLock;

pub const CHEST:&str="finterlab:block/closed_chest";
pub const LECTERN:&str="minecraft:block/lectern";

pub fn model(name:&str)->Option<&'static str> {
    match name.split('[').next()? {
        "minecraft:chest"=>Some(CHEST),
        "minecraft:lectern"=>Some(LECTERN),
        _=>None,
    }
}

// Clockwise turns from north. The latch in our closed model faces south.
pub fn turns(name:&str,model:&str)->usize {
    let north=match prop(name,"facing") {
        Some("east")=>1,Some("south")=>2,Some("west")=>3,_=>0,
    };
    if model==CHEST {(north+2)%4}else{north}
}

// Only our bundled axis-aligned elements, never JSON from a plan or the user.
// Bake once, in the corner order of Horizon's block model UVs.
fn template()->Option<Vec<SceneTexturedQuad>> {
    let model:serde_json::Value=serde_json::from_str(include_str!(
        "../assets/finterlab/models/block/closed_chest.json")).ok()?;
    let sprite=model["textures"]["skin"].as_str()?;
    let mut faces=Vec::new();
    for part in model["elements"].as_array()? {
        let [x,y,z]:[f32;3]=serde_json::from_value(part["from"].clone()).ok()?;
        let [a,b,c]:[f32;3]=serde_json::from_value(part["to"].clone()).ok()?;
        for (side,face) in part["faces"].as_object()? {
            let corners=match side.as_str() {
                "north"=>[[a,b,z],[a,y,z],[x,y,z],[x,b,z]],
                "south"=>[[x,b,c],[x,y,c],[a,y,c],[a,b,c]],
                "west"=>[[x,b,z],[x,y,z],[x,y,c],[x,b,c]],
                "east"=>[[a,b,c],[a,y,c],[a,y,z],[a,b,z]],
                "up"=>[[x,b,z],[x,b,c],[a,b,c],[a,b,z]],
                "down"=>[[x,y,c],[x,y,z],[a,y,z],[a,y,c]],
                _=>return None,
            };
            let [u,v,s,t]:[f32;4]=serde_json::from_value(face["uv"].clone()).ok()?;
            let uv=[[u,v],[u,t],[s,t],[s,v]];
            let shade=match side.as_str() {
                "up"=>0xffffffff,"down"=>0xff888888,"east"|"west"=>0xffbbbbbb,_=>0xffdddddd,
            };
            faces.push(SceneTexturedQuad::new(sprite,corners.map(|p|p.map(|n|n/16.)),
                uv.map(|p|p.map(|n|n/16.)),shade));
        }
    }
    Some(faces)
}

pub fn mini_box(out:&mut Vec<SceneTexturedQuad>,pos:Pos,b:crate::silhouette::Bounds,color:u32) {
    if out.len()+6>SCENE_MAX_TEXTURED_QUADS {return;}
    let [x,y,z,a,h,c]=b.map(|v|v as f32);
    let uv=[[0.,0.],[0.,1.],[1.,1.],[1.,0.]];
    for face in [
        [[a,h,z],[a,y,z],[x,y,z],[x,h,z]],[[x,h,c],[x,y,c],[a,y,c],[a,h,c]],
        [[x,h,z],[x,y,z],[x,y,c],[x,h,c]],[[a,h,c],[a,y,c],[a,y,z],[a,h,z]],
        [[x,h,z],[x,h,c],[a,h,c],[a,h,z]],[[x,y,c],[x,y,z],[a,y,z],[a,y,c]],
    ] {
        let points=face.map(|p|std::array::from_fn(|i|p[i]+pos[i] as f32));
        out.push(SceneTexturedQuad::new("minecraft:block/white_concrete",points,uv,color));
    }
}

pub fn miniature(out:&mut Vec<SceneTexturedQuad>,pos:Pos,name:&str) {
    if model(name)!=Some(CHEST){
        if let Some(visual)=crate::silhouette::visual(name) {
            if out.len()+6*visual.boxes.len()>SCENE_MAX_TEXTURED_QUADS {return;}
            for b in visual.boxes {mini_box(out,pos,b,visual.color);}
        }else if let Some(id)=name.split('[').next().and_then(|s|s.strip_prefix("minecraft:")) {
            // 26.3 has 64 disconnected, postless wall states and three
            // immature upper crop states with no native faces. Keep ordinary
            // walls and mature plants on the active pack's native path.
            if id.ends_with("_wall") && prop(name,"up")==Some("false") &&
                ["north","south","east","west"].iter().all(|k|prop(name,k)==Some("none")) {
                mini_box(out,pos,[0.25,0.,0.25,0.75,1.,0.75],0xffa49e94);
            }else if id=="pitcher_crop" && prop(name,"half")==Some("upper") &&
                matches!(prop(name,"age"),Some("0"|"1"|"2")) {
                mini_box(out,pos,[0.375,0.,0.375,0.625,0.375,0.625],0xff79a960);
            }
        }
        return;
    }
    static FACES:OnceLock<Vec<SceneTexturedQuad>>=OnceLock::new();
    let faces=FACES.get_or_init(||template().unwrap_or_default());
    if out.len()+faces.len()>SCENE_MAX_TEXTURED_QUADS {return;}
    let turn=turns(name,CHEST);
    out.extend(faces.iter().cloned().map(|mut q|{
        for p in &mut q.corners {
            for _ in 0..turn { *p=[1.-p[2],p[1],p[0]]; }
            for i in 0..3 {p[i]+=pos[i] as f32;}
        }
        q
    }));
}

#[derive(Default)]
pub struct Chests {
    pub faces:Vec<SceneTexturedQuad>,
    fallback:OnceLock<Vec<SceneTexturedQuad>>,
}
impl Chests {
    pub fn draw(&self,draw:&mut dyn mod_api::DrawContext,bounds:[f32;4],scene:&mod_api::Scene,
                view:mod_api::SceneView)->bool {
        use mod_api::{SceneError,SceneWithQuadsError as Error};
        if self.faces.is_empty(){return false;}
        let mut result=draw.draw_scene_with_quads(bounds,scene,view,&self.faces);
        if matches!(result,Err(Error::UnknownSprite{..})) {
            // Some GUI atlases omit entity sprites. Keep the same depth and
            // silhouette using block sprites; build the substitute only once.
            let faces=self.fallback.get_or_init(||self.faces.iter().cloned().map(|mut q|{
                if q.sprite!="minecraft:entity/chest/normal" {return q;}
                let lock=q.uv.iter().all(|[u,v]|*u<=1.5/16. && *v<=1.25/16.);
                q.sprite=if lock {"minecraft:block/iron_block"}else{"minecraft:block/oak_planks"}.into();
                q.uv=[[0.,0.],[0.,1.],[1.,1.],[1.,0.]];
                q
            }).collect());
            result=draw.draw_scene_with_quads(bounds,scene,view,faces);
        }
        matches!(result,Ok(())|Err(Error::Scene(SceneError::TooManyScenes)))
    }
}

#[cfg(test)]
pub fn universal()->[String;2] {
    let data=std::fs::read("../ci/plan/FinterLab-Test.schem").unwrap();
    let clip=crate::format::decode(&data,false).unwrap();
    assert_eq!(clip.count,16);
    [CHEST,LECTERN].map(|id|clip.palette.iter().find(|s|model(s)==Some(id)).unwrap().clone())
}

#[test]
fn special_blocks_f8_missing_entity_sprite() {
    use mod_api::{DrawContext,Scene,SceneView,SceneWithQuadsError};
    struct Atlas(u8);
    impl DrawContext for Atlas {
        fn draw_scene_with_quads(&mut self,_:[f32;4],_:&Scene,_:SceneView,faces:&[SceneTexturedQuad])
            ->Result<(),SceneWithQuadsError>{
            self.0+=1;
            if faces[0].sprite=="minecraft:entity/chest/normal" {
                return Err(SceneWithQuadsError::UnknownSprite{index:0});
            }
            assert_eq!(faces.iter().filter(|q|q.sprite=="minecraft:block/iron_block").count(),5);
            assert_eq!(faces.iter().filter(|q|q.sprite=="minecraft:block/oak_planks").count(),10);
            Ok(())
        }
    }
    let mut chests=Chests::default();
    miniature(&mut chests.faces,[1,0,2],&universal()[0]);
    let mut atlas=Atlas(0);
    assert!(chests.draw(&mut atlas,[0.,0.,32.,32.],&Scene::new(vec![]),SceneView::new([0.;3],0.,0.,1.)));
    assert_eq!(atlas.0,2);
}

#[test]
fn f8_empty_variants_are_visible_but_normal_walls_and_crops_use_the_pack() {
    let mut faces=Vec::new();
    for water in [false,true] {
        for (up,north,expected) in [(false,"none",6),(true,"none",0),(false,"low",0),(false,"tall",0)] {
            let name=format!("minecraft:tuff_wall[east=none,north={north},south=none,up={up},waterlogged={water},west=none]");
            faces.clear();
            miniature(&mut faces,[0;3],&name);
            assert_eq!(faces.len(),expected,"{name}");
        }
    }
    for half in ["lower","upper"] {for age in 0..=4 {
        let name=format!("minecraft:pitcher_crop[age={age},half={half}]");
        faces.clear();
        miniature(&mut faces,[0;3],&name);
        assert_eq!(faces.len(),if half=="upper" && age<3 {6}else{0},"{name}");
    }}
}
