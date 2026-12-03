use crate::rdict::streamers::streamer_types::StreamerSTL;
use crate::rdict::StreamerElement;
use crate::rdict::{Streamer, StreamerInfo};
use crate::rmeta::{ESTLType, EnumNamed};
use crate::Marshaler;

pub(crate) mod db;
pub(crate) mod streamer_types;
pub(crate) mod streamers_db_gen_helpers;
mod streamers_db_generated;

pub(crate) fn vector_branch_type<T: Marshaler>(
    item_class: &str,
) -> (String, Option<StreamerInfo>) {
    // ROOT already has collection dictionaries for these primitive vectors.
    // Use their C++ names so other readers can use those dictionaries, too.
    let builtin = match item_class {
        "int32_t" => Some("vector<int>"),
        "uint32_t" => Some("vector<unsigned int>"),
        "double" => Some("vector<double>"),
        _ => None,
    };
    if let Some(name) = builtin {
        return (name.to_owned(), None);
    }

    let name = T::class_name();
    let etype = EnumNamed::from_string(item_class).unwrap();
    let mut element = StreamerElement::new(&name, EnumNamed::Streamer.into(), 24, 0);
    element.ename = name.clone();
    let streamer = Streamer::Stl(StreamerSTL {
        element,
        vtype: ESTLType::STLvector,
        ctype: etype.into(),
    });
    let info = StreamerInfo::new_from_streamerq(name.clone(), vec![streamer]);
    (name, Some(info))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_builtin_dictionaries_for_common_numeric_vectors() {
        let (signed, streamer) = vector_branch_type::<Vec<i32>>("int32_t");
        assert_eq!(signed, "vector<int>");
        assert!(streamer.is_none());

        let (unsigned, streamer) = vector_branch_type::<Vec<u32>>("uint32_t");
        assert_eq!(unsigned, "vector<unsigned int>");
        assert!(streamer.is_none());

        let (double, streamer) = vector_branch_type::<Vec<f64>>("double");
        assert_eq!(double, "vector<double>");
        assert!(streamer.is_none());
    }
}
