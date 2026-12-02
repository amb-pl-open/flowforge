//! Volume field files (`0/p`, `0/U`, ...) and boundary-condition editing.

use crate::ast::{Dict, Value};
use crate::writer::value_string;

/// One file from the `0/` directory.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldFile {
    pub name: String,
    pub raw: Dict,
}

/// A boundary patch and its OpenFOAM patch type.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub name: String,
    pub patch_type: String,
}

impl FieldFile {
    pub fn new(name: impl Into<String>, raw: Dict) -> Self {
        Self {
            name: name.into(),
            raw,
        }
    }

    pub fn class(&self) -> Option<&str> {
        self.raw.get_str("class")
    }

    pub fn dimensions(&self) -> Option<String> {
        self.raw.get("dimensions").map(value_string)
    }

    pub fn internal_field(&self) -> Option<&Value> {
        self.raw.get("internalField")
    }

    pub fn internal_field_text(&self) -> Option<String> {
        self.raw.get("internalField").map(value_string)
    }

    pub fn boundary_field(&self) -> Option<&Dict> {
        self.raw.get_dict("boundaryField")
    }

    pub fn patches(&self) -> Vec<Patch> {
        let mut out = Vec::new();
        if let Some(bf) = self.boundary_field() {
            for entry in &bf.entries {
                let patch_type = entry
                    .value
                    .as_dict()
                    .and_then(|d| d.get_str("type"))
                    .unwrap_or("")
                    .to_owned();
                out.push(Patch {
                    name: entry.key.clone(),
                    patch_type,
                });
            }
        }
        out
    }

    pub fn patch_dict(&self, name: &str) -> Option<&Dict> {
        self.boundary_field().and_then(|bf| bf.get_dict(name))
    }

    pub fn patch_dict_mut(&mut self, name: &str) -> Option<&mut Dict> {
        self.raw
            .get_dict_mut("boundaryField")
            .and_then(|bf| bf.get_dict_mut(name))
    }

    pub fn patch_type(&self, name: &str) -> Option<&str> {
        self.patch_dict(name).and_then(|d| d.get_str("type"))
    }

    pub fn set_patch_type(&mut self, name: &str, patch_type: &str) -> bool {
        match self.patch_dict_mut(name) {
            Some(dict) => {
                dict.set_str("type", patch_type);
                true
            }
            None => false,
        }
    }

    pub fn patch_value(&self, name: &str, entry: &str) -> Option<&Value> {
        self.patch_dict(name).and_then(|d| d.get(entry))
    }

    /// Set a patch entry to `uniform <value>`, creating the patch if needed.
    pub fn set_patch_uniform(&mut self, name: &str, entry: &str, value: Value) -> bool {
        let boundary = match self.raw.get_dict_mut("boundaryField") {
            Some(b) => b,
            None => return false,
        };
        let patch = boundary.ensure_dict(name);
        patch.set(
            entry,
            Value::Sequence(vec![Value::Word("uniform".into()), value]),
        );
        true
    }

    /// Set `internalField` to `uniform <value>`.
    pub fn set_internal_uniform(&mut self, value: Value) {
        self.raw.set(
            "internalField",
            Value::Sequence(vec![Value::Word("uniform".into()), value]),
        );
    }
}
