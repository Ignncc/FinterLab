//! Temporary client state for a server-authorized creative placement.
//! Source indices survive all rotations and mirrors; air takes no wire space.
use crate::{blueprint::{self,Blueprint},lang::Language,placement::Phase,scene::Pos};
use std::sync::Arc;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Stage { Sending, Scan, Write, Spawn, Reverting, Cancelling, Paused }

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Counts {
    pub stage:Stage,
    pub done:usize,
    pub total:usize,
}
impl Counts {
    pub fn server((phase,done,total):(Phase,usize,usize),paused:bool,cancelling:bool)->Self {
        let stage=if paused {Stage::Paused} else {match phase {
            Phase::Scan=>Stage::Scan,
            Phase::Entities|Phase::Write=>Stage::Write,
            Phase::Spawn=>Stage::Spawn,
            Phase::Rollback if cancelling=>Stage::Cancelling,
            Phase::Rollback=>Stage::Reverting,
        }};
        Self{stage,done:if paused && phase==Phase::Scan {0}else{done},total}
    }
    // One ordered message per step. Even an all-skipped scan is only 16 KiB.
    // Never forward state values, world coordinates, or block entity data.
    pub fn encode(self,sequence:u32,indices:&[u32])->Vec<u8>{
        let mut data=Vec::with_capacity(13+4*indices.len());
        data.push(match self.stage {
            Stage::Scan=>1,Stage::Write=>2,Stage::Spawn=>3,Stage::Reverting=>4,
            Stage::Cancelling=>5,Stage::Paused=>6,Stage::Sending=>0,
        });
        for value in [sequence,self.done as u32,self.total as u32].into_iter().chain(indices.iter().copied()){
            data.extend(value.to_le_bytes());
        }
        data
    }
    fn label(self,lang:Language)->String{
        let action=match self.stage {
            Stage::Sending=>lang.text("Enviando","Sending"),
            Stage::Scan=>lang.text("Comprobando","Checking"),
            Stage::Write=>lang.text("Colocando","Placing"),
            Stage::Spawn=>lang.text("Entidades","Entities"),
            Stage::Reverting=>lang.text("Error · restaurando","Error · rolling back"),
            Stage::Cancelling=>lang.text("Cancelando","Cancelling"),
            Stage::Paused=>lang.text("En pausa","Paused"),
        };
        let percent=(self.done as u64*100/self.total.max(1) as u64).min(100);
        let unit=match self.stage {
            Stage::Scan=>lang.text("revisados","checked"),
            Stage::Reverting|Stage::Cancelling=>lang.text("restantes","left"),
            _=>lang.text("bloques","blocks"),
        };
        format!("{action} · {percent}% · {}/{} {unit}",self.done,self.total)
    }
}

pub struct Build {
    pub hidden:Arc<Vec<u64>>,
    pub changed:Vec<Pos>,
    pub label:Arc<str>,
    pub counts:Counts,
    sequence:u32,
    silent_ticks:u16,
    pub cancel_sent:bool,
}
impl Build {
    pub fn new(volume:usize,total:usize,lang:Language)->Result<Self,String>{
        let mut bits=Vec::new();
        let words=volume.div_ceil(64);
        bits.try_reserve_exact(words).map_err(|_|blueprint::LIMIT)?;
        bits.resize(words,0);
        let counts=Counts{stage:Stage::Sending,done:0,total};
        Ok(Self{hidden:Arc::new(bits),changed:vec![],label:counts.label(lang).into(),counts,
            sequence:0,silent_ticks:0,cancel_sent:false})
    }
    // Count only silence after upload. Permission pauses require the owner
    // to return and have no fixed duration.
    pub fn expired(&mut self)->bool {
        if self.counts.stage==Stage::Paused && !self.cancel_sent {return false;}
        self.silent_ticks=self.silent_ticks.saturating_add(1);
        self.silent_ticks>=600
    }
    pub fn receive(&mut self,data:&[u8],clip:&Blueprint,lang:Language)->bool {
        let Some((&code,body))=data.split_first() else{return false;};
        let (words,tail)=body.as_chunks::<4>();
        let [seq,done,total,indices @ ..]=words else{return false;};
        let seq=u32::from_le_bytes(*seq);
        let done=u32::from_le_bytes(*done) as usize;
        let total=u32::from_le_bytes(*total) as usize;
        if !tail.is_empty() || self.sequence.checked_add(1)!=Some(seq) || done>total || total>clip.count {return false;}
        let stage=match code {
            1=>Stage::Scan,2=>Stage::Write,3=>Stage::Spawn,4=>Stage::Reverting,
            5=>Stage::Cancelling,6=>Stage::Paused,_=>return false,
        };
        if self.hidden.len()!=clip.data.len().div_ceil(64) ||
            indices.iter().any(|b|clip.data.get(u32::from_le_bytes(*b) as usize).is_none_or(|&v|v==0)){return false;}
        self.sequence=seq;
        self.silent_ticks=0;
        self.changed.clear();
        let hidden=Arc::make_mut(&mut self.hidden);
        for &bytes in indices {
            let i=u32::from_le_bytes(bytes) as usize;
            let bit=1<<(i%64);
            if hidden[i/64]&bit==0 {
                hidden[i/64]|=bit;
                self.changed.push(blueprint::local(clip.span,i));
            }
        }
        let counts=Counts{stage,done,total};
        if self.counts!=counts {
            self.counts=counts;
            self.label=counts.label(lang).into();
        }
        true
    }
}
