//! `blockMeshDict` reading: vertices, blocks and boundary patches.

use crate::ast::{Dict, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub indices: [usize; 8],
    pub cells: [usize; 3],
    pub grading: String,
}

impl Block {
    pub fn cell_count(&self) -> u64 {
        self.cells[0] as u64 * self.cells[1] as u64 * self.cells[2] as u64
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoundaryPatch {
    pub name: String,
    pub patch_type: String,
    pub face_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshSummary {
    pub blocks: usize,
    pub cells: u64,
    pub vertices: usize,
    pub patches: Vec<BoundaryPatch>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockMeshDict {
    pub raw: Dict,
}

impl BlockMeshDict {
    pub fn new(raw: Dict) -> Self {
        Self { raw }
    }

    pub fn convert_to_meters(&self) -> f64 {
        self.raw.get_f64("convertToMeters").unwrap_or(1.0)
    }

    pub fn vertices(&self) -> Vec<[f64; 3]> {
        let mut out = Vec::new();
        if let Some(items) = self.raw.get("vertices").and_then(Value::as_list) {
            for item in items {
                if let Some(coords) = item.as_list() {
                    let mut point = [0.0f64; 3];
                    for (axis, value) in coords.iter().take(3).enumerate() {
                        point[axis] = value.as_f64().unwrap_or(0.0);
                    }
                    out.push(point);
                }
            }
        }
        out
    }

    pub fn blocks(&self) -> Vec<Block> {
        let mut out = Vec::new();
        let items = match self.raw.get("blocks").and_then(Value::as_list) {
            Some(items) => items,
            None => return out,
        };
        let mut i = 0;
        while i < items.len() {
            let is_hex = matches!(&items[i], Value::Word(w) if w == "hex");
            if is_hex {
                let indices = items.get(i + 1).and_then(Value::as_list);
                let cells = items.get(i + 2).and_then(Value::as_list);
                if let (Some(indices), Some(cells)) = (indices, cells) {
                    let mut block_indices = [0usize; 8];
                    for (k, value) in indices.iter().take(8).enumerate() {
                        block_indices[k] = value.as_f64().unwrap_or(0.0).max(0.0) as usize;
                    }
                    let mut block_cells = [1usize; 3];
                    for (k, value) in cells.iter().take(3).enumerate() {
                        block_cells[k] = value.as_f64().unwrap_or(1.0).max(1.0) as usize;
                    }
                    let grading = match items.get(i + 3) {
                        Some(Value::Word(word)) => word.clone(),
                        _ => String::new(),
                    };
                    let consumed = if grading.is_empty() { 3 } else { 5 };
                    out.push(Block {
                        indices: block_indices,
                        cells: block_cells,
                        grading,
                    });
                    i += consumed;
                    continue;
                }
            }
            i += 1;
        }
        out
    }

    pub fn cell_count(&self) -> u64 {
        self.blocks().iter().map(Block::cell_count).sum()
    }

    pub fn boundary(&self) -> Vec<BoundaryPatch> {
        let mut out = Vec::new();
        let items = match self.raw.get("boundary").and_then(Value::as_list) {
            Some(items) => items,
            None => return out,
        };
        let mut i = 0;
        while i + 1 < items.len() {
            if let Value::Word(name) = &items[i] {
                if let Some(dict) = items[i + 1].as_dict() {
                    let patch_type = dict.get_str("type").unwrap_or("patch").to_owned();
                    let face_count = dict
                        .get("faces")
                        .and_then(Value::as_list)
                        .map(|faces| faces.len())
                        .unwrap_or(0);
                    out.push(BoundaryPatch {
                        name: name.clone(),
                        patch_type,
                        face_count,
                    });
                    i += 2;
                    continue;
                }
            }
            i += 1;
        }
        out
    }

    pub fn summary(&self) -> MeshSummary {
        MeshSummary {
            blocks: self.blocks().len(),
            cells: self.cell_count(),
            vertices: self.vertices().len(),
            patches: self.boundary(),
        }
    }
}
