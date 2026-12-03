//! Minimal STL parser for the viewport. Pure Rust; millimetres in.

#[derive(Clone, Debug)]
pub struct Surface {
    pub name: String,
    pub triangles: Vec<[[f32; 3]; 3]>,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Surface {
    pub fn center(&self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }
}

/// Parse one STL surface from bytes. Millimetres are scaled to metres when the
/// model is clearly in mm.
pub fn parse_surface(name: &str, bytes: &[u8]) -> Option<Surface> {
    let triangles = parse(bytes)?;
    if triangles.is_empty() {
        return None;
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for triangle in &triangles {
        for vertex in triangle {
            for axis in 0..3 {
                min[axis] = min[axis].min(vertex[axis]);
                max[axis] = max[axis].max(vertex[axis]);
            }
        }
    }
    let extent = (max[0] - min[0]).max(max[1] - min[1]).max(max[2] - min[2]);
    let scale = if extent > 10.0 { 0.001 } else { 1.0 };
    let triangles = triangles
        .into_iter()
        .map(|triangle| triangle.map(|vertex| vertex.map(|value| value * scale)))
        .collect::<Vec<_>>();
    Some(Surface {
        name: name.to_owned(),
        triangles,
        min: min.map(|value| value * scale),
        max: max.map(|value| value * scale),
    })
}

fn parse(bytes: &[u8]) -> Option<Vec<[[f32; 3]; 3]>> {
    if bytes.starts_with(b"solid") && contains(bytes, b"facet") {
        parse_ascii(bytes)
    } else {
        parse_binary(bytes)
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn parse_ascii(bytes: &[u8]) -> Option<Vec<[[f32; 3]; 3]>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut vertices = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("vertex") {
            continue;
        }
        let x = parts.next()?.parse::<f32>().ok()?;
        let y = parts.next()?.parse::<f32>().ok()?;
        let z = parts.next()?.parse::<f32>().ok()?;
        vertices.push([x, y, z]);
    }
    Some(
        vertices
            .chunks_exact(3)
            .map(|chunk| [chunk[0], chunk[1], chunk[2]])
            .collect(),
    )
}

fn parse_binary(bytes: &[u8]) -> Option<Vec<[[f32; 3]; 3]>> {
    if bytes.len() < 84 {
        return None;
    }
    let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
    if bytes.len() < 84 + count * 50 {
        return None;
    }
    let mut triangles = Vec::with_capacity(count);
    for index in 0..count {
        let base = 84 + index * 50 + 12;
        let mut vertices = [[0.0f32; 3]; 3];
        for vertex in 0..3 {
            for axis in 0..3 {
                let offset = base + vertex * 12 + axis * 4;
                vertices[vertex][axis] = f32::from_le_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ]);
            }
        }
        triangles.push(vertices);
    }
    Some(triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_quad() {
        let source = b"solid s\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 20 0 0\nvertex 20 20 0\nendloop\nendfacet\nendsolid\n";
        let surface = parse_surface("s", source).expect("surface");
        assert_eq!(surface.triangles.len(), 1);
        assert!(
            (surface.max[0] - 0.02).abs() < 1e-6,
            "max {:?}",
            surface.max
        );
    }
}
