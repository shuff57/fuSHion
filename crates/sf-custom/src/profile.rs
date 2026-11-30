//! Connector dimensions: how a printed brick meets real bricks.

use crate::{CustomError, Result};
use serde::{Deserialize, Serialize};
use std::f64::consts::SQRT_2;

/// The shape of the studs on top of a brick.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StudStyle {
    /// A plain solid cylinder, [`StudProfile::stud_diameter`] wide.
    Solid,
    /// **Experimental.** Slant 3D's "LEGO v2" stud, as shown in *We Made a Better LEGO (For 3D
    /// Printing)*, reshaped so it fits standard bricks: two neighbouring studs of a row along
    /// the long outside edge are fused into one peanut (two lobes joined by a narrow waist),
    /// and a leaf-spring fin is cut out of each lobe on the outer side. The fin is split from
    /// the stud by a narrow slot that hooks out through the lobe's outer edge, and a pocket in
    /// the brick's top (the fin's outline grown by `pocket_margin`) frees its underside, so it
    /// hangs from its root near the waist and
    /// presses on the receiving brick's wall with a steady force. Every stud is fused: an
    /// odd run of three or more studs gets one **triple** (three lobes, two waists, fins on
    /// the two end lobes; the middle lobe is the plain stud circle on both sides), placed as
    /// near the middle of the run as its parity allows. A row with neighbours on both sides
    /// (the middle row of a 3-wide brick) is fused the same way but has no fins. A stud that
    /// would stand alone in its row (a 1×1) cannot be made: the part is refused.
    ///
    /// The outline is made of tangent arcs only. In each lobe's own frame (origin at the lobe
    /// centre, `u` toward the fin side, `v` away from the waist):
    /// * the **inner side** and the far end are the plain stud circle (`stud_diameter / 2`),
    ///   so the tubes of a brick pushed on sit tangent to it as on a round stud;
    /// * the **waist** is cut on both sides by arcs about the two tube positions beside it,
    ///   `tube_outer_diameter / 2 + waist_clearance` in radius, so a tube clears the waist
    ///   whether the brick on top is aligned or one row to the side;
    /// * on the **fin side** a convex arc tangent to the waist arc carries the fin out to
    ///   `u = fin_reach` at `v = -fin_peak`, and a wide arc tangent to it rejoins the stud
    ///   circle tangentially at `blend_angle` degrees, inside the slot's mouth, so the cap
    ///   beyond the hook stays on the stud circle;
    /// * on the inner side a round of radius `waist_round` joins the stud circle to the waist.
    ///
    /// The slot's centre line runs straight along `v` at `u = slot_offset + slot_width / 2`
    /// from where the fin's root is `root_width` wide to a hook: a 135° turn of radius
    /// `hook_radius` toward the fin side, its inner edge leaving the lobe before the turn ends
    /// heading 45° back toward the waist; the slot ends there, out of the lobe, inside the
    /// pocket. The hook's outer edge peaks [`SLANT_CAP`] mm (along
    /// `v`) short of the stud circle's far edge, so the stud keeps a cap there.
    SlantV2 {
        /// How far the fin reaches from the lobe centre across the row, in mm. A brick pushed
        /// on has its wall's inside face `pitch / 2 - clearance - wall` out (2.7 mm), so 2.85
        /// presses the fin 0.15 mm into its slot.
        fin_reach: f64,
        /// How far toward the waist from the lobe centre the fin reaches furthest, in mm.
        fin_peak: f64,
        /// Where the fin's outline rejoins the stud circle, in degrees from the fin direction
        /// toward the lobe's far end. It must lie inside the slot's mouth.
        blend_angle: f64,
        /// Gap left between the waist and a tube of a brick pushed on, in mm.
        waist_clearance: f64,
        /// Radius of the round joining a lobe's inner side to the waist, in mm.
        waist_round: f64,
        /// Width of the slot that frees each fin, in mm (also the gap the fin flexes into).
        slot_width: f64,
        /// How far the slot's inner edge lies outboard of the lobe's centre line, in mm.
        slot_offset: f64,
        /// Width of the fin's solid root, across the row from the slot's end to the waist
        /// arc, in mm. It sets where the slot starts.
        root_width: f64,
        /// Radius of the slot's hook, on its centre line, in mm.
        hook_radius: f64,
        /// Depth of the pocket cut into the brick's top under each fin, in mm.
        pocket_depth: f64,
        /// How far the pocket reaches past the fin all round, in mm: the pocket is the fin's
        /// footprint grown by this margin (lines moved out parallel, arcs to concentric arcs,
        /// convex corners rounded), so it shows as an even gap around the fin. On the slot
        /// side it ends inside the slot (it must be under `slot_width`). At the root it stops
        /// on the line where the fin attaches and fades out into the waist on a tangent arc;
        /// past the fin's tip a tangent round carries it over to the slot's far edge, so from
        /// above it reads as one smooth line. The default, half the slot, puts the pocket's
        /// edge on the slot's centre line.
        #[serde(default = "default_pocket_margin")]
        pocket_margin: f64,
    },
    /// The **X2** stud, confirmed by test prints: a hollow round stud split into fingers
    /// that flare out near the top, so the fingers spring in as a tube or wall squeezes them.
    /// It stands in a groove cut round it in the top, which lengthens the fingers.
    ///
    /// Seen from the side: the neck is [`StudProfile::stud_diameter`] (Ø4.8) from the groove's
    /// floor (`groove_depth` under the top face) up to `neck_height` above the top face; it
    /// widens to `flare_diameter` at `flare_height`, then narrows to `tip_diameter` at the
    /// top, [`StudProfile::stud_height`] above the top face (a lead-in). A bore of
    /// `bore_diameter` runs from the top down to the groove's floor, and `slits` straight slits
    /// `slit_width` wide (one along X; with 2, a second along Y) cut it into fingers down to the
    /// groove's floor. The groove is a Ø`groove_diameter` pocket round each stud.
    Flared {
        /// Widest diameter, at `flare_height` (X2: 5.00 mm).
        flare_diameter: f64,
        /// Diameter at the very top (the lead-in), mm.
        tip_diameter: f64,
        /// Height above the top face where the neck starts to widen, mm.
        neck_height: f64,
        /// Height above the top face of the widest point, mm.
        flare_height: f64,
        /// Diameter of the bore, mm.
        bore_diameter: f64,
        /// Width of each slit, mm.
        slit_width: f64,
        /// Number of slits: 1 (two fingers) or 2 crossed (four fingers, X2).
        slits: u8,
        /// Diameter of the groove round each stud, mm.
        groove_diameter: f64,
        /// Depth of the groove below the top face, mm.
        groove_depth: f64,
    },
}

impl StudStyle {
    /// The X2 stud: Ø5.00 flare, four fingers (two crossed 0.5 mm slits), Ø2.6 bore, flare
    /// from 0.6 to 1.25 mm above the top, Ø4.4 at the top, in a Ø5.8 × 0.6 mm groove.
    pub fn x2() -> Self {
        StudStyle::Flared {
            flare_diameter: 5.0,
            tip_diameter: 4.4,
            neck_height: 0.6,
            flare_height: 1.25,
            bore_diameter: 2.6,
            slit_width: 0.5,
            slits: 2,
            groove_diameter: 5.8,
            groove_depth: 0.6,
        }
    }

    /// The radius a stud of this style reaches out to (its flare, for a flared stud).
    pub fn outer_radius(&self, stud_diameter: f64) -> f64 {
        match *self {
            StudStyle::Flared { flare_diameter, .. } => flare_diameter.max(stud_diameter) / 2.0,
            _ => stud_diameter / 2.0,
        }
    }
}

/// Solid cap a Slant v2 lobe keeps beyond its slot's hook, in mm.
pub const SLANT_CAP: f64 = 0.75;
/// Thinnest floor a Slant v2 pocket may leave above the hollow, in mm.
pub const MIN_POCKET_FLOOR: f64 = 0.8;
/// Thinnest solid a Slant v2 slot may leave to the waist, in mm (thinner does not print
/// reliably).
pub const MIN_FIN_SECTION: f64 = 0.5;

/// The connector dimensions of a printed brick, all in millimetres.
///
/// A brick `w × d` studs is `pitch·n − 2·clearance` wide on each axis and
/// `plates · plate_height` tall (without its studs).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StudProfile {
    /// Distance between neighbouring stud centres.
    pub pitch: f64,
    /// How far each outside wall is pulled in from the stud grid, per side.
    pub clearance: f64,
    /// Outside diameter of a stud.
    pub stud_diameter: f64,
    /// Height of a stud above the brick's top face.
    pub stud_height: f64,
    /// Height of one plate (a brick is three plates).
    pub plate_height: f64,
    /// Thickness of the solid top above the hollow underside.
    pub top_thickness: f64,
    /// Thickness of the side walls (and, on slopes, of the sloped roof).
    pub wall: f64,
    /// Outside diameter of the bottom tubes between each 2×2 group of studs.
    pub tube_outer_diameter: f64,
    /// Inside diameter of the bottom tubes.
    pub tube_inner_diameter: f64,
    /// Solid round studs, or Slant 3D's v2 peanut studs.
    pub stud_style: StudStyle,
    /// Centre ribs under 2-wide bricks: a cross-wall between the two long walls through every
    /// second tube, which keeps the long walls from bowing (see [`RIB_THICKNESS`]).
    #[serde(default = "yes")]
    pub center_ribs: bool,
    /// Chamfer on the bottom outer edges and the tube bottoms, against elephant's foot, in mm
    /// (0 for none).
    #[serde(default = "default_chamfer")]
    pub bottom_chamfer: f64,
    /// Thin vertical ribs on the inner faces of the walls that grip the studs of a brick
    /// pushed in from below. With round studs, one at each stud position along every wall
    /// (centred where a stud meets the wall), as on LEGO's own bricks. With fused studs, only
    /// on the end walls (whose normal runs along the rows), two per stud position centred
    /// [`FUSED_RIB_OFFSET`] either side of it: the long walls are left to the fins of the
    /// brick below, and a fin turned toward an end wall (a fused brick below turned 90°)
    /// meets an off-centre rib as a round stud would. Each stands
    /// [`StudProfile::wall_rib_protrusion`] proud of the wall, [`WALL_RIB_WIDTH`] wide, from
    /// the bottom edge (with a [`StudProfile::wall_rib_lead_in`] lead-in) up into the top.
    /// Off by default: Slant 3D dropped them as too fine a tolerance for FDM.
    #[serde(default)]
    pub wall_ribs: bool,
    /// How far each wall rib presses into a standard stud pushed in from below, in mm.
    #[serde(default = "default_rib_interference")]
    pub wall_rib_interference: f64,
    /// Radius of the rounds on the vertical outside edges (the corners of the outline, convex
    /// and concave), in mm; 0 for sharp corners. At most [`StudProfile::wall`], so the square
    /// hollow keeps a full wall at every corner, and more than the bottom chamfer.
    #[serde(default)]
    pub edge_radius: f64,
    /// Compliant sockets (round studs only): springs in the hollow that grip studs pushed in
    /// from below (see [`crate::socket`]). `None`: the plain hollow of the stud style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<crate::socket::SocketSpec>,
    /// Split tubes with a cone at the root, and walls lined to grip where there is no tube
    /// (see [`crate::split`]). `None`: plain tubes and walls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<crate::split::SplitSpec>,
}

/// Thickness of a centre rib, in mm.
pub const RIB_THICKNESS: f64 = 1.0;
/// Height of a centre rib's lower edge above the bottom of the brick, in mm: above a stud
/// (1.8 mm) pushed in from below, with room for elephant's foot.
pub const RIB_GAP: f64 = 2.2;

/// Width of a wall rib along its wall, in mm.
pub const WALL_RIB_WIDTH: f64 = 0.6;
/// Largest lead-in chamfer on a wall rib's lower inner edge, in mm (it is at most ⅔ of the
/// rib's protrusion).
pub const WALL_RIB_LEAD_IN: f64 = 0.2;
/// How far a fused-stud brick's end-wall ribs are centred either side of a stud's centre
/// line, in mm. Over a rib there (1.4–2.0 mm off the centre line) the fin side of a lobe is
/// within about 0.01 mm of the stud circle, so a fin turned toward the rib meets it as a
/// round stud would; at the centre line a fin reaches 0.45 mm past the circle.
pub const FUSED_RIB_OFFSET: f64 = 1.7;

fn yes() -> bool {
    true
}

fn default_chamfer() -> f64 {
    0.2
}

fn default_pocket_margin() -> f64 {
    0.25
}

fn default_rib_interference() -> f64 {
    0.05
}

impl Default for StudProfile {
    /// The split-fit profile, [`StudProfile::split_fit`]: the one every user-facing path
    /// builds.
    fn default() -> Self {
        Self::split_fit()
    }
}

impl StudProfile {
    /// A standard brick with plain round studs: the dimensions Slant 3D's online brick
    /// generator uses for FDM prints (read from its client-side code): pitch 8.0 mm, 0.1 mm inset per side, studs Ø4.8 × 1.8 mm, plate
    /// 3.2 mm (brick 9.6 mm), top 1.0 mm, walls 1.2 mm, tubes Ø6.51 / Ø4.8 mm. Like Slant's
    /// v2 brick, it also has centre ribs and a 0.2 mm bottom chamfer. fuSHion no longer makes
    /// these (it makes [`StudProfile::fused`] bricks); the fit checks use this profile as the
    /// model of a standard brick pushed onto or under a fused one.
    pub fn standard_fdm() -> Self {
        Self {
            pitch: 8.0,
            clearance: 0.1,
            stud_diameter: 4.8,
            stud_height: 1.8,
            plate_height: 3.2,
            top_thickness: 1.0,
            wall: 1.2,
            tube_outer_diameter: 6.51,
            tube_inner_diameter: 4.8,
            stud_style: StudStyle::Solid,
            center_ribs: true,
            bottom_chamfer: default_chamfer(),
            wall_ribs: false,
            wall_rib_interference: default_rib_interference(),
            edge_radius: 0.0,
            socket: None,
            split: None,
        }
    }

    /// **The profile fuSHion builds its printed bricks with**: the fits confirmed by test
    /// prints (2026-11-25).
    /// * **X2 studs** ([`StudStyle::x2`]): hollow, four fingers, Ø5.00 flare, 1.7 mm tall, in a
    ///   0.6 mm groove (the top is 1.25 mm thick so 0.65 mm stays under the groove).
    /// * **L2 tubes**: split tubes Ø6.76 (r 3.38, 0.12 mm into a Ø4.8 stud), bore Ø4.84, slit
    ///   0.75 mm across, with a cone at the root (cone L) that stiffens where the tube hangs
    ///   from the top ([`crate::split::SplitSpec::l2_e3`]).
    /// * **E3 walls**: where a stud has no tube beside it (1-wide bricks and arms), the walls
    ///   are lined so the hollow is 4.50 mm across, 0.15 mm into each side of a Ø4.8 stud,
    ///   with a 0.2 mm × 0.4 mm lead-in at the bottom.
    ///
    /// Any footprint works (a 1×1 too). No centre ribs (they would stop the tubes flexing),
    /// 0.4 mm rounded vertical edges, a 0.3 mm bottom chamfer (also the tubes' lead-in).
    pub fn split_fit() -> Self {
        Self {
            stud_height: 1.7,
            top_thickness: 1.25,
            tube_outer_diameter: 6.76,
            tube_inner_diameter: 4.84,
            stud_style: StudStyle::x2(),
            center_ribs: false,
            bottom_chamfer: 0.3,
            edge_radius: 0.4,
            split: Some(crate::split::SplitSpec::l2_e3()),
            ..Self::standard_fdm()
        }
    }

    /// **Prototype.** Plain round studs (Ø4.8 × 1.8, set `stud_diameter` to calibrate a
    /// printer) on top, and **compliant sockets** underneath: in-plane springs that grip
    /// studs pushed in from below (see [`crate::socket`]), numbers for a 0.2–0.25 mm nozzle
    /// ([`crate::socket::SocketSpec::fine`]). Any footprint works, a 1×1 and 1-wide bricks
    /// included; there are no fused-unit rules. Walls 1.2 mm and 0.3 mm clear of a stud,
    /// rigid Ø6.4 tubes as stops, no centre ribs, 0.4 mm rounded vertical edges, a 0.2 mm
    /// bottom chamfer.
    pub fn compliant_socket() -> Self {
        Self {
            tube_outer_diameter: 6.4,
            center_ribs: false,
            edge_radius: 0.4,
            socket: Some(crate::socket::SocketSpec::fine()),
            ..Self::standard_fdm()
        }
    }

    /// [`StudProfile::compliant_socket`] for a 0.4 mm nozzle: 0.6 mm fingers and slots
    /// ([`crate::socket::SocketSpec::nozzle04`]).
    pub fn compliant_socket_nozzle04() -> Self {
        Self {
            socket: Some(crate::socket::SocketSpec::nozzle04()),
            ..Self::compliant_socket()
        }
    }

    /// **Experimental, not yet test-printed.** Slant 3D's "LEGO v2" peanut stud with
    /// leaf-spring fins (see [`StudStyle::SlantV2`]), in a geometry that fits standard
    /// bricks: lobes are the Ø4.8 mm stud circle on the inner side and reach 2.85 mm on the
    /// fin side (0.15 mm into the wall of a brick pushed on), the waist is cut 0.05 mm clear
    /// of the tubes beside it (1.39 mm wide), and 0.5 mm slots 0.25–0.75 mm outboard of each
    /// lobe's centre line leave a 0.8 mm fin root and hook out with a 1.2 mm hook, over
    /// 0.6 mm pockets that follow each fin's outline 0.25 mm out. The top is 1.4 mm thick
    /// (instead of 1.0) so 0.8 mm of floor stays under each pocket. Everything else is
    /// [`StudProfile::standard_fdm`]. Print a test pair before trusting the clutch.
    pub fn slant_v2_experimental() -> Self {
        Self {
            top_thickness: 1.4,
            stud_style: StudStyle::SlantV2 {
                fin_reach: 2.85,
                fin_peak: 0.3,
                blend_angle: 40.0,
                waist_clearance: 0.05,
                waist_round: 0.5,
                slot_width: 0.5,
                slot_offset: 0.25,
                root_width: 0.8,
                hook_radius: 1.2,
                pocket_depth: 0.6,
                pocket_margin: default_pocket_margin(),
            },
            ..Self::standard_fdm()
        }
    }

    /// **The profile fuSHion builds its custom bricks with.** Fused studs only (pairs and
    /// triples, see [`StudStyle::SlantV2`]), as [`StudProfile::slant_v2_experimental`], with
    /// the vertical outside edges rounded to 0.4 mm. Centre ribs are on; wall ribs are off.
    pub fn fused() -> Self {
        Self {
            edge_radius: 0.4,
            ..Self::slant_v2_experimental()
        }
    }

    /// [`StudProfile::fused`] for a 0.4 mm nozzle: the slot is 0.6 mm wide and the pocket
    /// band 0.45 mm, so both are at least one extrusion line wide (the default 0.25 mm band
    /// is narrower than a 0.4 mm nozzle's line and would close up). The slot grows inward
    /// (offset 0.15 mm, hook radius 1.3 mm), so the fin, its 0.63 mm root and its 0.15 mm
    /// grip are exactly those of [`StudProfile::fused`]; the pocket leaves a 0.6 mm rim to
    /// the brick's outside face.
    pub fn fused_nozzle04() -> Self {
        let mut p = Self::fused();
        if let StudStyle::SlantV2 {
            slot_offset,
            slot_width,
            hook_radius,
            pocket_margin,
            ..
        } = &mut p.stud_style
        {
            *slot_offset = 0.15;
            *slot_width = 0.6;
            *hook_radius = 1.3;
            *pocket_margin = 0.45;
        }
        p
    }

    /// The old name of [`StudProfile::slant_v2_experimental`].
    #[deprecated(note = "renamed to `slant_v2_experimental`")]
    pub fn compliant_v2_experimental() -> Self {
        Self::slant_v2_experimental()
    }

    /// How far a wall rib stands proud of the wall's inner face, in mm: from the inner face
    /// (`pitch / 2 − clearance − wall` from a stud centre) to the surface of a
    /// `stud_diameter` stud pushed in from below, plus
    /// [`StudProfile::wall_rib_interference`]. With round studs the rib is centred on the
    /// stud (0.35 mm for the standard numbers); with fused studs it is centred
    /// [`FUSED_RIB_OFFSET`] off it, so it meets the stud circle at its inner edge,
    /// `FUSED_RIB_OFFSET − WALL_RIB_WIDTH / 2` off the centre line (0.801 mm).
    pub fn wall_rib_protrusion(&self) -> f64 {
        let r = self.stud_diameter / 2.0;
        let reach = match self.stud_style {
            StudStyle::Solid | StudStyle::Flared { .. } => r,
            StudStyle::SlantV2 { .. } => {
                let s = FUSED_RIB_OFFSET - WALL_RIB_WIDTH / 2.0;
                (r * r - s * s).max(0.0).sqrt()
            }
        };
        self.pitch / 2.0 - self.clearance - self.wall - reach + self.wall_rib_interference
    }

    /// The lead-in chamfer on a wall rib's lower inner edge, in mm.
    pub fn wall_rib_lead_in(&self) -> f64 {
        WALL_RIB_LEAD_IN.min(self.wall_rib_protrusion() * 2.0 / 3.0)
    }

    /// Height of a body `plates` plates tall (studs not included).
    pub fn body_height(&self, plates: u32) -> f64 {
        f64::from(plates) * self.plate_height
    }

    /// Checks that the numbers make a printable brick: every size finite and positive, the
    /// walls thinner than half a stud cell, the tubes and studs fitting inside a cell, and a
    /// v2 stud's slot, hook and pocket fitting inside its lobe and the brick's top.
    pub fn validate(&self) -> Result<()> {
        let named = [
            ("pitch", self.pitch),
            ("clearance", self.clearance),
            ("stud_diameter", self.stud_diameter),
            ("stud_height", self.stud_height),
            ("plate_height", self.plate_height),
            ("top_thickness", self.top_thickness),
            ("wall", self.wall),
            ("tube_outer_diameter", self.tube_outer_diameter),
            ("tube_inner_diameter", self.tube_inner_diameter),
        ];
        for (name, v) in named {
            if !(v.is_finite() && v > 0.0) {
                return Err(CustomError::InvalidProfile(format!(
                    "{name} must be a positive number of mm, got {v}"
                )));
            }
        }
        let bad = |why: String| Err(CustomError::InvalidProfile(why));
        if !(self.bottom_chamfer.is_finite() && self.bottom_chamfer >= 0.0) {
            return bad(format!(
                "bottom_chamfer must be 0 or a positive number of mm, got {}",
                self.bottom_chamfer
            ));
        }
        if self.bottom_chamfer > self.wall / 2.0 {
            return bad("the bottom chamfer must be at most half a wall".into());
        }
        if self.pitch > 32.0 {
            return bad(format!("pitch {} mm is not a brick pitch", self.pitch));
        }
        if self.clearance * 2.0 + self.wall * 2.0 >= self.pitch * 0.9 {
            return bad("walls and clearance leave no hollow inside a 1-stud cell".into());
        }
        if self.stud_diameter >= self.pitch - 2.0 * self.clearance {
            return bad("a stud is wider than its cell".into());
        }
        if self.tube_inner_diameter >= self.tube_outer_diameter {
            return bad("tube inner diameter must be smaller than its outer diameter".into());
        }
        if self.bottom_chamfer > (self.tube_outer_diameter - self.tube_inner_diameter) / 4.0 {
            return bad("the bottom chamfer must be at most half a tube wall".into());
        }
        // A tube sits on a cell corner; it must clear the inner walls of a 2-wide brick.
        if self.tube_outer_diameter / 2.0 >= self.pitch - self.clearance - self.wall {
            return bad("bottom tubes would cut into the side walls".into());
        }
        if self.top_thickness >= self.plate_height {
            return bad("top thickness must be less than one plate".into());
        }
        if !(self.edge_radius.is_finite() && self.edge_radius >= 0.0) {
            return bad(format!(
                "edge_radius must be 0 or a positive number of mm, got {}",
                self.edge_radius
            ));
        }
        // A round of radius r leaves (wall − r)·√2 + r of wall across a square hollow corner:
        // at least the wall only while r ≤ wall.
        if self.edge_radius > self.wall {
            return bad(format!(
                "edge_radius {} mm is more than the wall ({} mm): the hollow's square corners would thin the wall",
                self.edge_radius, self.wall
            ));
        }
        if self.edge_radius > 0.0 && self.edge_radius <= self.bottom_chamfer {
            return bad("edge_radius must be more than the bottom chamfer (or 0)".into());
        }
        if self.wall_ribs {
            if !(self.wall_rib_interference.is_finite() && self.wall_rib_interference >= 0.0) {
                return bad(format!(
                    "wall_rib_interference must be 0 or a positive number of mm, got {}",
                    self.wall_rib_interference
                ));
            }
            let t = self.wall_rib_protrusion();
            if !(0.1..=1.0).contains(&t) {
                return bad(format!(
                    "wall ribs would stand {t:.3} mm proud of the wall (0.1–1.0 mm makes a rib)"
                ));
            }
        }
        if let StudStyle::SlantV2 { .. } = self.stud_style {
            crate::slant::Lobe::new(self)?;
        }
        if let StudStyle::Flared {
            flare_diameter,
            tip_diameter,
            neck_height,
            flare_height,
            bore_diameter,
            slit_width,
            slits,
            groove_diameter,
            groove_depth,
        } = self.stud_style
        {
            let named = [
                ("flare_diameter", flare_diameter),
                ("tip_diameter", tip_diameter),
                ("neck_height", neck_height),
                ("flare_height", flare_height),
                ("bore_diameter", bore_diameter),
                ("slit_width", slit_width),
                ("groove_diameter", groove_diameter),
                ("groove_depth", groove_depth),
            ];
            for (name, v) in named {
                if !(v.is_finite() && v > 0.0) {
                    return bad(format!("{name} must be a positive number of mm, got {v}"));
                }
            }
            let r = self.stud_diameter / 2.0;
            if !(neck_height < flare_height && flare_height < self.stud_height) {
                return bad("a flared stud needs neck_height < flare_height < stud_height".into());
            }
            if flare_diameter < self.stud_diameter || tip_diameter > flare_diameter {
                return bad("a flared stud widens from its neck and narrows to its tip".into());
            }
            if bore_diameter / 2.0 > r - 0.6 || bore_diameter >= tip_diameter - 1.2 {
                return bad("a flared stud's bore leaves fingers under 0.6 mm thick".into());
            }
            if !(slits == 1 || slits == 2) {
                return bad(format!("a flared stud has 1 or 2 slits, not {slits}"));
            }
            // The crossed slits meet inside the bore.
            if slit_width / SQRT_2 >= bore_diameter / 2.0 || slit_width < 0.3 {
                return bad("flared-stud slits must be 0.3 mm or more and meet inside the bore".into());
            }
            if groove_diameter <= flare_diameter + 0.4 {
                return bad("the groove must reach past the flare".into());
            }
            if groove_diameter / 2.0 > self.pitch / 2.0 - self.clearance - 0.4 {
                return bad("the groove would leave under 0.4 mm to the outside face".into());
            }
            if self.top_thickness - groove_depth < 0.6 {
                return bad("the groove leaves under 0.6 mm of top under it".into());
            }
        }
        if let Some(s) = &self.split {
            if self.socket.is_some() {
                return bad("split tubes and compliant sockets don't go together".into());
            }
            if matches!(self.stud_style, StudStyle::SlantV2 { .. }) {
                return bad("split tubes go with round or flared studs".into());
            }
            s.validate(self)?;
        }
        Ok(())
    }
}
