use crate::model::RetakeSeeds;

/// SV2 2.3.1's choir generator (RVA 0x1c3880) retains the duration and
/// pitch retakes, then derives a separate acoustic seed for each global seat.
pub(super) fn choir_member(original: Option<RetakeSeeds>, seat: usize) -> Option<RetakeSeeds> {
    original.map(|mut seeds| {
        let increment = 2 * u64::from(seeds.timbre) + 1;
        let state = increment
            .wrapping_mul(0x5851_f42d_4c95_7f2e)
            .wrapping_add(0x12d3_d7b1_ed8e_e314)
            .wrapping_add((seat as u64).wrapping_mul(0x018f_ade9_0000_0000));
        seeds.timbre = (((state >> 45) ^ (state >> 27)) as u32).rotate_right((state >> 59) as u32);
        seeds
    })
}
