//! Visual-only surrogates for fluids, invisible technical states and entity renderers.
//! Coordinates are normalized, oriented, and shared by the scene, world and outline.
use crate::survival::prop;
use mod_api::StateCollision;

pub type Bounds=[f64;6];
pub struct Shape {
    pub color:u32,
    pub boxes:Vec<Bounds>,
}
fn rotate([x,y,z,a,b,c]:Bounds)->Bounds {[1.-c,y,x,1.-z,b,a]}
pub fn visual(name:&str)->Option<Shape> {
    let id=name.split('[').next()?.strip_prefix("minecraft:")?;
    let dir=match prop(name,"facing") {
        Some("east")=>1,Some("south")=>2,Some("west")=>3,
        _=>prop(name,"rotation").and_then(|v|v.parse::<usize>().ok()).map_or(0,|v|(v%16+2)/4),
    };
    let wall=id.contains("_wall_");
    let (color,mut boxes):(u32,Vec<Bounds>)=match id {
        "water"|"bubble_column"|"lava"=>{
            let level=prop(name,"level").and_then(|s|s.parse::<u8>().ok()).unwrap_or(0);
            let height=if level>=8 {16.}else{16.*f64::from(8-level)/9.};
            (if id=="lava"{0xfffe7318}else{0xff3989ed},vec![[0.,0.,0.,16.,height,16.]])
        }
        "end_portal"=>(0xff272045,vec![[0.,0.,0.,16.,12.,16.]]),
        "end_gateway"=>(0xff664e96,vec![[0.,0.,0.,16.,16.,16.]]),
        "light"|"barrier"|"structure_void"|"moving_piston"=>{
            let color=match id {"light"=>0xffffde68,"barrier"=>0xffed4444,_=>0xffd063fa};
            (color,vec![[6.,6.,6.,10.,10.,10.],[2.,7.,7.,14.,9.,9.],[7.,2.,7.,9.,14.,9.],[7.,7.,2.,9.,9.,14.]])
        }
        "conduit"=>(0xff75c5bf,vec![[5.,5.,5.,11.,11.,11.]]),
        "decorated_pot"=>(0xffab573b,vec![[1.,0.,1.,15.,13.,15.],[5.,13.,5.,11.,16.,11.]]),
        _ if id.ends_with("_head")||id.ends_with("_skull")=>{
            let b=if wall {[4.,4.,8.,12.,12.,16.]}else{[4.,0.,4.,12.,8.,12.]};
            (if id.starts_with("creeper"){0xff77bc63}else{0xffdbd6c9},vec![b])
        }
        _ if id.ends_with("_banner")=>{
            let b=if wall {vec![[1.,0.,14.,15.,15.,15.],[0.,14.,13.,16.,16.,16.]]}
                else{vec![[1.,3.,6.,15.,16.,7.],[7.,0.,7.,9.,16.,9.]]};
            (dye(id),b)
        }
        _ if id.ends_with("shulker_box")=>(dye(id),vec![[0.,0.,0.,16.,16.,16.]]),
        _ if id.ends_with("copper_golem_statue")=>(copper(id),vec![[4.,6.,4.,12.,14.,12.],
            [5.,0.,5.,11.,6.,11.],[7.,14.,7.,9.,16.,9.],[7.,7.,2.,9.,10.,4.]]),
        _ if id=="chest" || id.ends_with("_chest")=>{
            let color=match id {"ender_chest"=>0xff29555b,"trapped_chest"=>0xffbf6732,"chest"=>0xffca8a3f,_=>copper(id)};
            let (x,a)=match prop(name,"type"){Some("left")=>(0.,15.),Some("right")=>(1.,16.),_=>(1.,15.)};
            (color,vec![[x,0.,1.,a,14.,15.],[7.,8.,0.,9.,12.,1.]])
        }
        _=>return None,
    };
    for b in &mut boxes {
        *b=b.map(|n|n/16.);
        for _ in 0..dir {*b=rotate(*b);}
    }
    Some(Shape{color,boxes})
}
fn copper(id:&str)->u32 {
    if id.contains("oxidized"){0xff53a384}else if id.contains("weathered"){0xff719b78}
    else if id.contains("exposed"){0xffa47b63}else{0xffc87952}
}
fn dye(id:&str)->u32 {
    let colors=[0xffeeeeee,0xffee8732,0xffbd4abd,0xff57b5db,0xfff8c73a,0xff7fb92b,0xffe987ab,0xff45494d,
        0xff939693,0xff188c91,0xff8138ac,0xff3949a7,0xff805031,0xff577025,0xffb52d2e,0xff222327];
    crate::blueprint::DYES.iter().position(|s|id.starts_with(&format!("{s}_"))).map_or(0xff9668a4,|i|colors[i])
}
pub fn collision(shape:Option<StateCollision>)->Vec<Bounds> {
    let Some(StateCollision::Fixed(boxes)|StateCollision::Contextual(boxes))=shape else{return vec![]};
    boxes.into_iter().filter(|b|b.iter().all(|n|n.is_finite()) &&
        (0..3).all(|a|b[a]<b[a+3] && b[a]>=-1. && b[a+3]<=2.)).take(12).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fluid_height_and_wall_attachment() {
        let h=|level|visual(&format!("minecraft:water[level={level}]")).unwrap().boxes[0][4];
        assert!(h(0)>h(7) && h(7)>0. && h(8)==1.);
        assert_eq!(visual("minecraft:player_wall_head[facing=east]").unwrap().boxes[0][0],0.);
        assert!(visual("minecraft:air").is_none());
        assert!(visual("minecraft:spruce_shelf").is_none());
    }
}

#[cfg(test)]
#[test]
fn all_93_vanilla_types_without_json_faces_get_a_visible_shape() {
    let ids="barrier black_banner black_shulker_box black_wall_banner
        blue_banner blue_shulker_box blue_wall_banner brown_banner
        brown_shulker_box brown_wall_banner bubble_column chest
        conduit copper_chest copper_golem_statue creeper_head
        creeper_wall_head cyan_banner cyan_shulker_box cyan_wall_banner
        decorated_pot dragon_head dragon_wall_head end_gateway
        end_portal ender_chest exposed_copper_chest exposed_copper_golem_statue
        gray_banner gray_shulker_box gray_wall_banner green_banner
        green_shulker_box green_wall_banner lava light
        light_blue_banner light_blue_shulker_box light_blue_wall_banner light_gray_banner
        light_gray_shulker_box light_gray_wall_banner lime_banner lime_shulker_box
        lime_wall_banner magenta_banner magenta_shulker_box magenta_wall_banner
        moving_piston orange_banner orange_shulker_box orange_wall_banner
        oxidized_copper_chest oxidized_copper_golem_statue piglin_head piglin_wall_head
        pink_banner pink_shulker_box pink_wall_banner player_head
        player_wall_head purple_banner purple_shulker_box purple_wall_banner
        red_banner red_shulker_box red_wall_banner shulker_box
        skeleton_skull skeleton_wall_skull structure_void trapped_chest
        water waxed_copper_chest waxed_copper_golem_statue waxed_exposed_copper_chest
        waxed_exposed_copper_golem_statue waxed_oxidized_copper_chest waxed_oxidized_copper_golem_statue waxed_weathered_copper_chest
        waxed_weathered_copper_golem_statue weathered_copper_chest weathered_copper_golem_statue white_banner
        white_shulker_box white_wall_banner wither_skeleton_skull wither_skeleton_wall_skull
        yellow_banner yellow_shulker_box yellow_wall_banner zombie_head
        zombie_wall_head";
    assert_eq!(ids.split_whitespace().count(),93);
    for id in ids.split_whitespace() {
        let visual=visual(&format!("minecraft:{id}")).unwrap_or_else(||panic!("{id}"));
        assert!(!visual.boxes.is_empty() && visual.color>>24!=0);
        for b in visual.boxes {
            assert!((0..3).all(|i|b[i]>=0. && b[i]<b[i+3] && b[i+3]<=1.),"{id}");
        }
    }
}
