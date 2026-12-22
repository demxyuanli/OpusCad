use occt_core::kernel::geomabs::JoinType;
use occt_topo::brep_offset::Mode;
use occt_topo::brep_offset_api_make_thick_solid::BRepOffsetApiMakeThickSolid;
use occt_topo::brep_gprop;
use occt_topo::primitives::BRepPrimBox;
use occt_topo::shape::TopoShape;
use occt_topo::topo_tools::{edges_of, faces_of, vertices_of};

fn describe(shape: &TopoShape) -> String {
    let vol = brep_gprop::volume(shape, 0.05);
    format!(
        "vol {:.3} faces {} edges {} verts {}",
        vol,
        faces_of(shape).len(),
        edges_of(shape).len(),
        vertices_of(shape).len()
    )
}

fn main() {
    let boxed: TopoShape = BRepPrimBox::make_box(4.0, 3.0, 2.0).solid.into();
    let faces = faces_of(&boxed);
    for join in [JoinType::Arc, JoinType::Intersection, JoinType::Tangent] {
        for inter in [false, true] {
            for tan in [false, true] {
                let mut thick = BRepOffsetApiMakeThickSolid::new();
                let closing = vec![faces[0].0.clone()];
                let res = thick.make_thick_solid_by_join(
                    &boxed,
                    &closing,
                    -0.2,
                    1e-3,
                    Mode::Skin,
                    inter,
                    false,
                    join,
                    tan,
                );
                println!(
                    "thick {:?} inter {} tan {} res {:?} done {} {}",
                    join,
                    inter,
                    tan,
                    res,
                    thick.is_done(),
                    thick
                        .shape()
                        .map(describe)
                        .unwrap_or_else(|| "none".to_string())
                );
            }
        }
    }
}
