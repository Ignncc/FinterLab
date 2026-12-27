//! Applied Horizon language. The native plan checker has no client session.
#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub enum Language { #[default] Spanish, English }
impl Language {
    pub fn from_code(code:Option<&str>)->Self {
        match code.and_then(|s|s.split(['_','-']).next()) {
            Some(id) if id.eq_ignore_ascii_case("en")=>Self::English,
            _=>Self::Spanish,
        }
    }
    pub fn text(self,es:&'static str,en:&'static str)->&'static str {
        if self==Self::English {en}else{es}
    }
}
