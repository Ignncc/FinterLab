//! World previews use registered file models, never world IDs guessed from local ordinals.
//! Only resolve the imported palette. The active pack supplies the actual blockstate rules.
use crate::{model_index, survival::prop};
use mod_api::{Host, Identifier, PackType, StandaloneModelForm};
use serde_json::Value;
use std::collections::HashMap;

fn entries()->impl Iterator<Item=(&'static str,u16)> {
    model_index::MODELS.lines().map(|line|match line.split_once(' ') {
        Some((key,mask))=>(key,u16::from_str_radix(mask,16).unwrap_or(0)),
        None=>(line,0),
    })
}
pub fn names()->impl Iterator<Item=String> {
    entries().map(|(key,_)|format!("minecraft:block/{key}"))
}
fn locked(key:&str,t:u8)->String {format!("finterlab:uv/{key}_{t}")}
pub fn register(forms:&mut Vec<StandaloneModelForm>) {
    for (key,mask) in entries() {
        for t in 1u8..16 {
            if mask&(1<<t)!=0 {
                forms.push(StandaloneModelForm::Rotated{id:locked(key,t),
                    model:format!("minecraft:block/{key}"),turns:[t/4,t%4,0],uvlock:true});
            }
        }
    }
}
fn test(name:&str,key:&str,options:&str)->bool {
    let Some(actual)=prop(name,key) else{return false};
    let neg=options.starts_with('!');
    options.trim_start_matches('!').split('|').any(|v|v==actual)!=neg
}
fn condition(name:&str,v:&Value)->bool {
    v.as_object().is_some_and(|terms|terms.iter().all(|(k,v)|match k.as_str() {
        "OR"=>v.as_array().is_some_and(|a|a.iter().any(|x|condition(name,x))),
        "AND"=>v.as_array().is_some_and(|a|a.iter().all(|x|condition(name,x))),
        _=>v.as_str().is_some_and(|s|test(name,k,s)),
    }))
}
fn matches_variant(name:&str,key:&str)->bool {
    key.is_empty() || key.split(',').all(|pair|pair.split_once('=').is_some_and(|(k,v)|test(name,k,v)))
}
fn choice(value:&Value)->Option<&Value> {
    let Some(parts)=value.as_array() else{return Some(value)};
    // Stable per palette. Do not change the material when the guide moves.
    let weight=|v:&Value|v.get("weight").and_then(Value::as_u64).unwrap_or(1).min(u32::MAX as u64);
    let mut slot=42u64.checked_rem(parts.iter().map(weight).sum())?;
    parts.iter().find(|p|{let n=weight(p);if slot<n {true}else{slot-=n;false}})
}
#[derive(Debug)]
pub struct Piece {
    pub model:String,
    pub uv:Option<String>,
    pub x:u8,
    pub y:u8,
}
fn piece(v:&Value)->Option<Piece> {
    let v=choice(v)?;
    let id=v.get("model")?.as_str()?;
    let model=if id.contains(':'){id.to_owned()}else{format!("minecraft:{id}")};
    if model.len()>256 {return None;}
    let turn=|key:&str|match v.get(key) {
        None=>Some(0u8),
        Some(value)=>{let a=value.as_i64()?; (a%90==0).then_some((a/90).rem_euclid(4) as u8)}
    };
    let (x,y)=(turn("x")?,turn("y")?);
    let uv=if x+y!=0 && v.get("uvlock").and_then(Value::as_bool)==Some(true) {
        model.strip_prefix("minecraft:block/").map(|key|locked(key,x*4+y))
    }else{None};
    Some(Piece{model,uv,x,y})
}
fn select(name:&str,def:&Value)->Option<Vec<Piece>> {
    if let Some(variants)=def.get("variants").and_then(Value::as_object) {
        let (_,v)=variants.iter().find(|(key,_)|matches_variant(name,key))?;
        return Some(vec![piece(v)?])
    }
    let mut selected=Vec::new();
    for part in def.get("multipart")?.as_array()? {
        if part.get("when").is_none_or(|w|condition(name,w)) {
            if selected.len()>=32 {return None;}
            selected.push(piece(part.get("apply")?)?);
        }
    }
    (!selected.is_empty()).then_some(selected)
}

#[derive(Default)]
pub struct Catalog {
    definitions:HashMap<String,Option<Value>>,
    source:std::sync::Weak<crate::blueprint::Blueprint>,
}
impl Catalog {
    pub fn current(&self,clip:&std::sync::Arc<crate::blueprint::Blueprint>)->bool {
        self.source.as_ptr()==std::sync::Arc::as_ptr(clip)
    }
    // Prepare on the client tick, never issue resource reads in a render callback.
    pub fn load(host:&dyn Host,clip:&std::sync::Arc<crate::blueprint::Blueprint>)->Self {
        let mut remaining=8*1024*1024;
        let mut definitions=HashMap::new();
        for name in &clip.palette {
            let Some(id)=name.split('[').next() else{continue};
            if definitions.contains_key(id) {continue;}
            if remaining==0 || definitions.len()>=4096 {break;}
            let read=||->Option<Vec<u8>>{
                let (namespace,path)=id.split_once(':')?;
                let key=Identifier::parse(&format!("{namespace}:blockstates/{path}.json")).ok()?;
                host.resource(PackType::ClientResources,&key)
            };
            let def=read().filter(|data|data.len()<=512*1024 && data.len()<=remaining)
                .and_then(|data|{remaining-=data.len();serde_json::from_slice(&data).ok()});
            definitions.insert(id.to_owned(),def);
        }
        Self{definitions,source:std::sync::Arc::downgrade(clip)}
    }
    pub fn resolve(&self,name:&str)->Option<Vec<Piece>> {
        select(name,self.definitions.get(name.split('[').next()?)?.as_ref()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn registration_covers_families_and_uv_forms() {
        let names:std::collections::HashSet<_>=names().collect();
        assert_eq!(names.len(),2604);
        for id in ["polished_deepslate_stairs_inner","mossy_stone_brick_stairs","spruce_shelf_unpowered",
            "dark_oak_shelf_right","polished_deepslate_slab_top","iron_bars_post","hopper","wall_torch"] {
            assert!(names.contains(&format!("minecraft:block/{id}")),"{id}");
        }
        let mut forms=Vec::new();
        register(&mut forms);
        assert!(forms.iter().any(|f|f.id()==locked("oak_stairs",11)));
    }
    #[test]
    fn winter_blocks_and_rotations_are_registered() {
        let index:HashMap<_,_>=entries().collect();
        for family in ["calcite","polished_calcite","polished_calcite_brick","packed_ice_brick","snow_brick"] {
            for suffix in ["slab","slab_top","stairs","stairs_inner","stairs_outer","wall_post","wall_side","wall_side_tall"] {
                let key=format!("{family}_{suffix}");
                let mask=if suffix.starts_with("stairs"){0xf0e}else if suffix.starts_with("wall_side"){0xe}else{0};
                assert_eq!(index.get(key.as_str()),Some(&mask),"{key}");
            }
        }
        for key in ["brittle_ice_0","brittle_ice_3","calcite_pillar_horizontal","chiseled_packed_ice",
            "chiseled_soulshale","ice_crystal","icicle_base_tip_merge","icicle_tip","polished_calcite_slab_double"] {
            assert!(index.contains_key(key),"{key}");
        }
        assert_eq!(index.values().map(|m|m.count_ones()).sum::<u32>(),2651);
    }
    #[test]
    fn actual_properties_select_oriented_parts() {
        let v=json!({"variants":{"facing=north,half=top":{"model":"block/steps","x":180,"y":270,"uvlock":true}}});
        let p=select("minecraft:steps[half=top,facing=north,waterlogged=false]",&v).unwrap();
        assert_eq!((p[0].x,p[0].y),(2,3));
        assert_eq!(p[0].uv.as_deref(),Some("finterlab:uv/steps_11"));
        assert!(select("minecraft:steps[facing=east,half=top]",&v).is_none());
        let m=json!({"multipart":[{"apply":{"model":"block/body"}},
            {"when":{"AND":[{"powered":"true"},{"OR":[{"side_chain":"right|left"},{"facing":"west"}]}]},
             "apply":[{"model":"block/pin","weight":1}] }]});
        assert_eq!(select("minecraft:spruce_shelf[powered=true,side_chain=left]",&m).unwrap().len(),2);
        assert_eq!(select("minecraft:spruce_shelf[powered=false,side_chain=left]",&m).unwrap().len(),1);
        assert!(select("minecraft:stone",&json!({"variants":{"":[]}})).is_none());
    }
}
