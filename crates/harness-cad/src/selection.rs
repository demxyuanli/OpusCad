//! Face-level selection targets resolved by CPU raycast against the tessellated
//! B-Rep build, stamped with document and revision scope.

use serde::{Deserialize, Serialize};

use crate::model::{CadBuild, CadMesh, CadPartRange};

/// A structured, revision-scoped reference to one B-Rep face.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SelectionTarget {
    pub kind: String,
    pub selection_id: String,
    pub node_id: String,
    pub face_id: u32,
    pub point: [f64; 3],
    pub normal: [f64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_id: Option<String>,
    pub document_id: String,
    pub revision_id: u64,
}

impl SelectionTarget {
    pub fn face_selection_id(document_id: &str, revision_id: u64, node_id: &str, face_id: u32) -> String {
        format!("sel:{document_id}:{revision_id}:{node_id}:{face_id}")
    }

    #[allow(clippy::too_many_arguments)]
    pub fn face(
        document_id: &str,
        revision_id: u64,
        node_id: &str,
        face_id: u32,
        point: [f64; 3],
        normal: [f64; 3],
        feature_id: Option<String>,
    ) -> Self {
        Self {
            kind: "face".to_string(),
            selection_id: Self::face_selection_id(document_id, revision_id, node_id, face_id),
            node_id: node_id.to_string(),
            face_id,
            point,
            normal,
            feature_id,
            document_id: document_id.to_string(),
            revision_id,
        }
    }

    pub fn matches_scope(&self, document_id: &str, revision_id: u64) -> bool {
        self.document_id == document_id && self.revision_id == revision_id
    }

    /// Project this selection into the evidence target recorded on bundles.
    pub fn as_evidence_target(&self) -> crate::evidence::EvidenceTarget {
        crate::evidence::EvidenceTarget {
            kind: self.kind.clone(),
            selection_id: self.selection_id.clone(),
            node_id: self.node_id.clone(),
            face_id: self.face_id,
            feature_id: self.feature_id.clone().unwrap_or_default(),
            point: Some(self.point),
            normal: Some(self.normal),
            document_id: self.document_id.clone(),
            revision_id: self.revision_id,
        }
    }

    /// Single-line summary suitable for prompts, state summaries, and UI chips.
    pub fn describe(&self) -> String {
        format!(
            "{} #{} @ [{:.2}, {:.2}, {:.2}] (selection_id={}, node={}, doc={} rev={})",
            self.kind,
            self.face_id,
            self.point[0],
            self.point[1],
            self.point[2],
            self.selection_id,
            self.node_id,
            self.document_id,
            self.revision_id
        )
    }
}

/// A CPU ray hit on one B-Rep face triangle.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceHit {
    pub face_id: u32,
    pub triangle_index: u32,
    pub point: [f64; 3],
    pub normal: [f64; 3],
    pub distance: f64,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(v, v).sqrt();
    if !length.is_finite() || length <= 1e-12 {
        return None;
    }
    Some([v[0] / length, v[1] / length, v[2] / length])
}

fn part_for_offset(parts: &[CadPartRange], offset: u32) -> Option<&CadPartRange> {
    parts
        .iter()
        .find(|part| part.index_start <= offset && offset < part.index_start.saturating_add(part.index_count))
}

fn raycast_mesh(
    mesh: &CadMesh,
    parts: &[CadPartRange],
    origin: [f64; 3],
    direction: [f64; 3],
) -> Option<FaceHit> {
    let dir = normalize(direction)?;
    let triangle_count = (mesh.indices.len() / 3).min(mesh.triangles);
    let mut best: Option<FaceHit> = None;
    for triangle_index in 0..triangle_count {
        let offset = (triangle_index * 3) as u32;
        let Some(part) = part_for_offset(parts, offset) else {
            continue;
        };
        let i0 = mesh.indices[triangle_index * 3] as usize;
        let i1 = mesh.indices[triangle_index * 3 + 1] as usize;
        let i2 = mesh.indices[triangle_index * 3 + 2] as usize;
        let (Some(p0), Some(p1), Some(p2)) = (
            mesh.positions.get(i0),
            mesh.positions.get(i1),
            mesh.positions.get(i2),
        ) else {
            continue;
        };
        let v0 = [p0[0] as f64, p0[1] as f64, p0[2] as f64];
        let v1 = [p1[0] as f64, p1[1] as f64, p1[2] as f64];
        let v2 = [p2[0] as f64, p2[1] as f64, p2[2] as f64];
        let e1 = sub(v1, v0);
        let e2 = sub(v2, v0);
        let pvec = cross(dir, e2);
        let det = dot(e1, pvec);
        if det.abs() < 1e-12 {
            continue;
        }
        let inv_det = 1.0 / det;
        let tvec = sub(origin, v0);
        let u = dot(tvec, pvec) * inv_det;
        if !(0.0..=1.0).contains(&u) || !u.is_finite() {
            continue;
        }
        let qvec = cross(tvec, e1);
        let v = dot(dir, qvec) * inv_det;
        if !(0.0..=1.0).contains(&v) || u + v > 1.0 + 1e-9 {
            continue;
        }
        let t = dot(e2, qvec) * inv_det;
        if !t.is_finite() || t <= 1e-6 {
            continue;
        }
        let better = match &best {
            None => true,
            Some(current) => {
                if t < current.distance - 1e-6 {
                    true
                } else if (t - current.distance).abs() <= 1e-6 {
                    part.face_id < current.face_id
                        || (part.face_id == current.face_id
                            && (triangle_index as u32) < current.triangle_index)
                } else {
                    false
                }
            }
        };
        if better {
            let mut normal = normalize(cross(e1, e2))?;
            if dot(normal, dir) > 0.0 {
                normal = [-normal[0], -normal[1], -normal[2]];
            }
            best = Some(FaceHit {
                face_id: part.face_id,
                triangle_index: triangle_index as u32,
                point: [
                    origin[0] + dir[0] * t,
                    origin[1] + dir[1] * t,
                    origin[2] + dir[2] * t,
                ],
                normal,
                distance: t,
            });
        }
    }
    best
}

/// Raycast the build's tessellated faces in render coordinates.
pub fn raycast_build_faces(
    build: &CadBuild,
    origin: [f64; 3],
    direction: [f64; 3],
) -> Option<FaceHit> {
    raycast_mesh(&build.mesh, &build.parts, origin, direction)
}

/// Resolve a ray hit into a revision-stamped [`SelectionTarget`].
pub fn resolve_face_selection(
    build: &CadBuild,
    node_id: &str,
    origin: [f64; 3],
    direction: [f64; 3],
) -> Option<SelectionTarget> {
    let hit = raycast_build_faces(build, origin, direction)?;
    Some(SelectionTarget::face(
        &build.document_id,
        build.revision_id,
        node_id,
        hit.face_id,
        hit.point,
        hit.normal,
        None,
    ))
}

/// Area-weighted centroid and area of one face's triangles in the build mesh.
pub fn face_mesh_metrics(
    mesh: &CadMesh,
    parts: &[CadPartRange],
    face_id: u32,
) -> Option<(f64, [f64; 3], usize)> {
    let mut area = 0.0f64;
    let mut centroid = [0.0f64; 3];
    let mut triangles = 0usize;
    for part in parts.iter().filter(|part| part.face_id == face_id) {
        let start = (part.index_start as usize) / 3;
        let end = ((part.index_start.saturating_add(part.index_count)) as usize / 3)
            .min(mesh.indices.len() / 3)
            .min(mesh.triangles);
        for triangle_index in start..end {
            let i0 = mesh.indices[triangle_index * 3] as usize;
            let i1 = mesh.indices[triangle_index * 3 + 1] as usize;
            let i2 = mesh.indices[triangle_index * 3 + 2] as usize;
            let (Some(p0), Some(p1), Some(p2)) = (
                mesh.positions.get(i0),
                mesh.positions.get(i1),
                mesh.positions.get(i2),
            ) else {
                continue;
            };
            let v0 = [p0[0] as f64, p0[1] as f64, p0[2] as f64];
            let v1 = [p1[0] as f64, p1[1] as f64, p1[2] as f64];
            let v2 = [p2[0] as f64, p2[1] as f64, p2[2] as f64];
            let tri_area = dot(cross(sub(v1, v0), sub(v2, v0)), cross(sub(v1, v0), sub(v2, v0))).sqrt() * 0.5;
            if !tri_area.is_finite() || tri_area <= 0.0 {
                continue;
            }
            area += tri_area;
            centroid[0] += (v0[0] + v1[0] + v2[0]) / 3.0 * tri_area;
            centroid[1] += (v0[1] + v1[1] + v2[1]) / 3.0 * tri_area;
            centroid[2] += (v0[2] + v1[2] + v2[2]) / 3.0 * tri_area;
            triangles += 1;
        }
    }
    if triangles == 0 || area <= 0.0 {
        return None;
    }
    Some((
        area,
        [
            centroid[0] / area,
            centroid[1] / area,
            centroid[2] / area,
        ],
        triangles,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::build;
    use crate::spec::{CadKind, CadSpec};

    fn box_build() -> CadBuild {
        let spec = CadSpec::for_kind(CadKind::Box);
        let mut build = build(&spec).expect("box build");
        build.document_id = "doc-test".to_string();
        build.revision_id = 7;
        build
    }

    #[test]
    fn top_and_bottom_rays_resolve_stable_face_ids() {
        let cad = box_build();
        let top = resolve_face_selection(&cad, "node-1", [0.0, 50.0, 0.0], [0.0, -1.0, 0.0])
            .expect("top hit");
        let bottom = resolve_face_selection(&cad, "node-1", [0.0, -50.0, 0.0], [0.0, 1.0, 0.0])
            .expect("bottom hit");
        assert_eq!(top.kind, "face");
        assert_eq!(top.document_id, "doc-test");
        assert_eq!(top.revision_id, 7);
        assert_eq!(top.face_id, top.face_id);
        assert_ne!(top.face_id, bottom.face_id);
        assert!(top.point[1] > 0.0);
        assert!(bottom.point[1] < 0.0);
        assert_eq!(top.selection_id, SelectionTarget::face_selection_id("doc-test", 7, "node-1", top.face_id));

        let repeated = resolve_face_selection(&cad, "node-1", [2.0, 50.0, 1.0], [0.0, -1.0, 0.0])
            .expect("repeated hit");
        assert_eq!(repeated.face_id, top.face_id);
        assert_eq!(repeated.selection_id, top.selection_id);
    }

    #[test]
    fn ray_miss_returns_none_and_side_faces_differ() {
        let cad = box_build();
        assert!(resolve_face_selection(&cad, "node-1", [0.0, 50.0, 0.0], [0.0, 1.0, 0.0]).is_none());
        assert!(resolve_face_selection(&cad, "node-1", [500.0, 50.0, 0.0], [0.0, -1.0, 0.0]).is_none());
        let right = resolve_face_selection(&cad, "node-1", [500.0, 0.0, 0.0], [-1.0, 0.0, 0.0])
            .expect("right hit");
        let front = resolve_face_selection(&cad, "node-1", [0.0, 0.0, 500.0], [0.0, 0.0, -1.0])
            .expect("front hit");
        assert_ne!(right.face_id, front.face_id);
        assert!(right.point[0] > 0.0);
        assert!(front.point[2] > 0.0);
    }

    #[test]
    fn every_hit_face_has_mesh_metrics() {
        let cad = box_build();
        let hit = raycast_build_faces(&cad, [0.0, 50.0, 0.0], [0.0, -1.0, 0.0]).expect("hit");
        let (area, centroid, triangles) =
            face_mesh_metrics(&cad.mesh, &cad.parts, hit.face_id).expect("metrics");
        assert!(area > 1.0);
        assert!(triangles >= 2);
        assert!(centroid[1] > 0.0);
    }

    #[test]
    fn scope_matching_rejects_stale_revision() {
        let target = SelectionTarget::face("doc", 3, "node", 1, [0.0; 3], [0.0; 3], None);
        assert!(target.matches_scope("doc", 3));
        assert!(!target.matches_scope("doc", 4));
        assert!(!target.matches_scope("other", 3));
    }
}
