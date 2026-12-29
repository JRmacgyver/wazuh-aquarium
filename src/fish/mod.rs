//! Balık türleri: biçim, doku ve bunların işlemsel üretimi.

pub mod meshgen;
pub mod species;
pub mod texgen;
pub mod turtle;

use meshgen::FishMesh;
use species::{species_here, Species, SpeciesId, ALL_SPECIES};
use texgen::FishTextures;

pub struct SpeciesAssets {
    pub species: Species,
    pub mesh: FishMesh,
    pub tex: FishTextures,
    pub albedo_mips: Vec<Vec<u8>>,
    pub detail_mips: Vec<Vec<u8>>,
}

/// Bütün türlerin ağlarını ve dokularını üretir (tür tablosu için).
pub fn build_assets() -> Vec<SpeciesAssets> {
    build(&ALL_SPECIES)
}

/// Yalnızca bu sistemde karşılaşılabilecek türlerinkini üretir: hiç görünmeyecek bir tür boşuna
/// yaklaşık 16 MB yer tutardı.
pub fn build_assets_here() -> Vec<SpeciesAssets> {
    build(&species_here())
}

/// Türler ayrı iş parçacıklarında boyanır.
fn build(ids: &[SpeciesId]) -> Vec<SpeciesAssets> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = ids
            .iter()
            .map(|id| {
                let id = *id;
                scope.spawn(move || {
                    let species = species::species(id);
                    let mesh = meshgen::generate(&species);
                    let tex = texgen::paint(&species, mesh.eye_uv);
                    let albedo_mips = texgen::mip_chain(&tex.albedo, tex.size, true);
                    let detail_mips = texgen::mip_chain(&tex.detail, tex.size, false);
                    SpeciesAssets { species, mesh, tex, albedo_mips, detail_mips }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("tür üretimi çöktü")).collect()
    })
}
