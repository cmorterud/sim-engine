//! Simple low-poly shapes, so that units and structures can be told apart at a glance.
//! Each shape fits in a box from -0.5 to 0.5 on every axis, faces +Y, and is scaled per instance.

use glam::Vec3;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Cube,
    /// The commander's upper body, which turns to face its work.
    Commander,
    /// The commander's legs, which face the way it walks.
    CommanderLegs,
    /// The engineer's construction arm, which turns to face its work.
    Engineer,
    /// The engineer's hull, which faces the way it drives.
    EngineerHull,
    /// The bot's upper body and gun, which turn to aim.
    Bot,
    BotLegs,
    HeavyWalkerLegs,
    /// The tank's turret and gun, which swivel to aim.
    Tank,
    TankHull,
    /// The artillery's barrel, which swivels to aim.
    Artillery,
    ArtilleryHull,
    Factory,
    Extractor,
    Generator,
    /// Twin bulk silos joined by a loading bridge.
    Storage,
    /// The point defense's gun, which swivels to aim.
    PointDefense,
    PointDefenseBase,
    Shell,
    /// A body with fins, pointing along +Y.
    Missile,
    Wreck,
    /// A conifer: a thin trunk under tiers of boughs.
    Tree,
    /// A squat, many-sided boulder.
    Rock,
    /// A pylon with an emitter on top.
    ShieldGenerator,
    /// A box with a launch rail tilted up.
    MissileLauncher,
    /// A low base with a tall laser mast.
    MissileDefense,
    /// A wide, low block with a hatch on top.
    NukeSilo,
    /// A drum with a ring of launch tubes.
    StrategicInterceptorSilo,
    /// A mast with a tilted dish.
    Radar,
    /// A cone wrapped in rings.
    StealthGenerator,
    /// A slab with four pillars around a glowing core, under a ring.
    RigYard,
    /// A wide, low drum with three stacks.
    GeothermalPlant,
    /// A block wrapped in rings.
    Fabricator,
    /// A fighter: a slim body with swept delta wings and a tail fin, pointing along +Y.
    Aircraft,
    /// A thick body with long straight wings and a tailplane, pointing along +Y.
    Bomber,
    /// A turret with two barrels raised to the sky, which swivels to aim.
    AntiAirGun,
    /// A low deck with four round landing pads and a control tower.
    Airfield,
    /// A gunship: a thick body under a rotor disc, with a tail boom, pointing along +Y.
    Gunship,
    /// A wide flying wing, pointing along +Y.
    StrategicBomber,
    /// A turret with one short, fat barrel raised to the sky, which swivels to aim.
    FlakGun,
    /// A turret carrying a box of missiles raised to the sky, which swivels to aim.
    SamLauncher,
    /// A heavy gun on a low armored base, its long barrel raised high, which swivels to aim.
    ArtilleryGun,
    /// Two long piers with a gantry across them, for building ships between.
    NavalFactory,
    /// A short hull with a square stern, one gun forward, and a team-colored helipad aft,
    /// pointing along +Y.
    Frigate,
    /// A long, lean hull with a long raked bow and a gun at each end.
    Destroyer,
    /// A hull widest amidships, with radar domes out past its sides on sponsons, so that from
    /// above it is a cross, and missile cells fore and aft.
    Cruiser,
    /// A broad hull with a blunt, round bow and three twin-gun turrets around a stepped tower.
    Battleship,
    /// A long, narrow hull with both turrets forward of a raked tower and missile cells aft.
    Battlecruiser,
    /// A low, rounded hull with a tower amidships.
    Submarine,
    /// A longer submarine with two rows of glowing missile hatches.
    MissileSubmarine,
    /// A trimaran: a slim hull between two outriggers, joined by a team-colored cross deck under
    /// a tall emitter mast.
    EscortCorvette,
    /// The tier 2 land factory: a rail-mounted bridge crane between twin stacks.
    FactoryT2,
    /// The land factory at tier 3: twin side gantries around an open assembly lane.
    FactoryT3,
    /// An arched hangar with a runway and a control tower.
    AirFactory,
    AirFactoryT2,
    AirFactoryT3,
    /// The tier 2 power generator: two cooling towers around a glowing core.
    GeneratorT2,
    /// The tier 3 power generator: a domed reactor ringed with vents.
    GeneratorT3,
    /// The tier 2 extractor: a bank of three hydraulic cylinders around a wellhead.
    ExtractorT2,
    /// The tier 3 extractor: a four-legged drilling tower topped by a crown block.
    ExtractorT3,
    /// The tier 2 naval factory: a covered workshop and a single pier-mounted jib crane.
    NavalFactoryT2,
    /// The tier 3 naval factory: a twin-girder bridge crane spanning the illuminated slip.
    NavalFactoryT3,
    /// Scaffolding around a structure being built: posts at the corners and rails between them.
    Scaffold,
    /// A ball of fire, glowing, for explosions.
    Fireball,
    /// A lumpy cloud of three balls, for smoke and missile trails.
    Smoke,
    /// A flat ring of foam on the water, for ships' wakes.
    Wake,
    /// A flat square laid on the ground, for craters and scorch marks, which the shader cuts round.
    Scar,
    /// A heavy fighter, pointing along +Y: a canard delta with a long nose, its wing set far
    /// back, two engines, and two tail fins.
    AirSuperiority,
    /// A long gunship with two rotors, pointing along +Y.
    HeavyGunship,
    /// A light four-wheeled car with a radar mast and a small gun.
    LandScout,
    /// A bot's upper body with a gatling arm and a grenade launcher on its shoulder.
    GrenadierWalker,
    /// A shield emitter on a tracked hull: a mast with a glowing ring and an orb.
    ShieldEmitter,
    /// A broad armored bot's upper body, with a cannon in each arm and shield emitters.
    HeavyWalker,
    /// A bulky bot's upper body, with one heavy cannon over its shoulder.
    SiegeWalker,
    /// A short, wide wedge of a boat with torpedo tubes along its sides and a team-colored
    /// chevron on its foredeck.
    TorpedoBoat,
    /// A gatling turret for the heavy point defense.
    HeavyPointDefense,
    /// A wall section: a block with crenellations along the top.
    Wall,
    /// An air transport, pointing along +Y: a long body with a cargo bay under it and a fan
    /// in a ring at each side.
    Transport,
    /// A recon plane, pointing along +Y: a slim body on long, straight, narrow wings, a T-tail,
    /// and a radar disc on a pylon over its back.
    Scout,
    /// A strike fighter, pointing along +Y: wings swept back, two tail fins, two engines, and
    /// bomb canisters under its wings.
    FighterBomber,
    /// A torpedo bomber, pointing along +Y: twin booms joined by a tailplane, either side of a
    /// short pod on straight wings, with a long torpedo slung under the pod.
    TorpedoBomber,
    /// A shield's dome: an open half-sphere, drawn see-through.
    Dome,
    /// Flat, around the feet of a selected mobile unit.
    SelectionRing,
    /// Flat, around the footprint of a selected structure.
    SelectionBox,
    /// A heavy tank's hull: wide tracks under armored skirts, a long sloped front, and engine
    /// grilles at the back.
    HeavyTankHull,
    /// A heavy tank's big turret, with a long gun, a cupola, and a bustle rack.
    HeavyTank,
    /// A hovercraft's hull: a rounded oval on a rubber skirt, with two big team-colored fan
    /// ducts at the stern. The only vehicle without corners.
    HoverHull,
    /// A long, light six-wheeled truck, with a cab in front and a pedestal on its bed.
    WheeledHull,
    /// A self-propelled heavy gun: a sloped casemate with a team-colored roof and a very long
    /// barrel.
    HeavyArtillery,
    /// A long, low team-colored box of missile tubes along a truck's bed.
    MissileRack,
    /// A bank of energy cells with glowing caps, on a slab.
    EnergyStorage,
    /// A sonar float with a hydrophone mast.
    Sonar,
    /// A deep scan array: a great sensor sphere on a tripod.
    DeepScan,
    /// The concrete foundation a structure on land stands on, with the team's corner marks.
    Apron,
    /// A long, narrow eight-wheeled truck with a cab in front, under a missile launcher's box.
    MissileTruck,
    /// A short, wide four-wheeled carrier with a cab in front, under a mobile shield's dome.
    ShieldCarrier,
    /// A long, narrow tracked hull under a self-propelled gun's casemate.
    CasemateHull,
    /// An engineer's tracked hull, longer, with a team-colored gun turret over its right track.
    CombatEngineerHull,
    /// A team-colored twin anti-aircraft gun on a truck's bed.
    TruckAntiAir,
    /// A mobile flak gun's wide round gun tub in team colors, with four barrels and a radar
    /// panel turning at its back.
    FlakTurret,
    /// A battleship's twin-gun turret, drawn on its own so that it turns to its gun's aim: its
    /// drum stands on the middle of its box, which is the hull's, where it sits on the deck.
    NavalTurret,
    /// A builder's beam to its work: a glowing rod along X, stretched from end to end.
    Beam,
    /// Wiring sunk in the floor between structures sharing adjacency: a dark cable along X with
    /// a glowing strip down its top, stretched from end to end.
    Cable,
    /// Where adjacency wiring meets a structure: a small box with a light on top.
    JunctionBox,
    /// One service bench carries both arms along the north edge of the T2 support yard.
    FactoryT2Support,
    /// Four independent tool stations leave an open cross aisle in the T3 support yard.
    FactoryT3Support,
    /// A flight-line service bench with twin receivers and two tools on one edge of the pad.
    AirFactoryT2Support,
    /// Four round tool stations around an open pad, with a raised flight-control booth.
    AirFactoryT3Support,
    /// An outfitting dock with a low stores shed on one pier and two service arms.
    NavalFactoryT2Support,
    /// A heavy fitting-out dock with twin lift towers, four corner arms and an open slip.
    NavalFactoryT3Support,
    /// A torpedo launcher's turret, low on the water: a wide team-colored drum, and two tubes
    /// under a hood.
    TorpedoLauncher,
    /// The T2 torpedo launcher's: a larger drum, with two pods of tubes either side of a cupola
    /// with a sonar mast.
    TorpedoLauncherT2,
    /// The T2 engineer's turntable, carrying two arms side by side, braced into one.
    EngineerT2,
    /// The T3 engineer's turntable, carrying three arms side by side, braced into one.
    EngineerT3,
    /// The T2 transport: a longer body with two pairs of stub wings and four ducted rotors.
    TransportT2,
    /// The T3 transport: a wide cargo body between two spars, with six ducted rotors.
    TransportT3,
    /// The spy plane: a long slender jet with a swept delta wing, two engine nacelles, and
    /// canted fins.
    SpyPlane,
    /// The field rig's upper body, slender where the commander's is broad: a narrow body, a small
    /// head, a mast and dish over its back, a thin tool arm on its left, and a thin gun on its
    /// right.
    FieldRig,
    /// The field rig's legs: a pelvis and two legs with their knees bent back, each on a
    /// three-toed foot pointing the way it walks.
    FieldRigLegs,
    /// The T2 radar: two huts, a taller mast, and two antennas crossing, turning together.
    RadarT2,
    /// The T2 sonar: a float with three outrigger pontoons on booms, and a taller mast.
    SonarT2,
    /// The T3 sonar: a broad octagonal float with four outrigger pontoons, a ring of hydrophone
    /// booms, and twin masts with pulsing rings either side of a central dome.
    SonarT3,
    /// The T2 point defense's turret: wider, with armored cheeks and two barrels.
    PointDefenseT2,
    /// The T3 artillery's gun, on its emplacement's turntable: a sloped casemate between braces,
    /// and a long barrel laid low, with recoil cylinders and a muzzle brake.
    ArtilleryGunT3,
    /// The T3 shield generator: the T2's column, ringed by four emitter pylons with lit tips.
    ShieldGeneratorT3,
    /// The T3 mass fabricator: a core on a slab, between four cooling fins in an X.
    FabricatorT3,
    /// The T3 artillery's emplacement, filling its four by four footprint: a slab ringed by
    /// sloped revetments, bunkers at its corners, ammunition rails, and a turntable for the gun.
    ArtilleryEmplacement,
    /// The mobile flak's hull, a half-track, long and narrow, with outriggers either side at
    /// mid-length: wheels, a hood, and a cab at the front, and tracks under a bed behind.
    FlakHull,
    /// What the T1 anti-air gun stands on: a pedestal on four splayed legs, a cross from above
    /// where a point defense is a ring. Each kind of defense has a mount of its own, so that
    /// they are told apart by more than their guns.
    AntiAirMount,
    /// The T2 point defense's mount: the point defense's ring, with a bastion at each corner.
    PointDefenseBaseT2,
    /// The flak cannon's mount: a square pit walled on all four sides, with the gun in the middle.
    FlakPit,
    /// The SAM launcher's mount: a hub with a broad outrigger to each side, a plus from above.
    SamOutriggers,
    /// The T3 heavy point defense's mount: an eight-sided bunker under the ring, buttressed on
    /// each side.
    HeavyDefenseBase,
    /// The T2 artillery's mount: an oblong firing pad with its trails dug in behind and
    /// ammunition stacked either side.
    ArtilleryPad,
    /// A laser cannon's turret, drawn on its own so that it turns to its aim, as a
    /// `NavalTurret` is: a drum under a housing, with a long ribbed emitter in place of barrels.
    LaserTurret,
    /// An artillery round, a bomb, or a flak shell in flight: a dark slug along x, the way it
    /// flies, with a narrower nose and a glowing base, where a `Shell` is all glow.
    Round,
    /// A gun's muzzle flash, out along +Y from its muzzle at -Y: a white-hot core in a star of
    /// flame, drawn for a moment as it fires (`render::effects`).
    MuzzleFlash,
    /// A ship's single gun on a drum, drawn on its own so that it turns to aim, as a
    /// `NavalTurret` is: the frigate's, the destroyer's, the cruiser's, and a submarine's deck
    /// gun, each drawn as large as its ship's own.
    DeckGun,
    /// The anti-air gun a ship carries, drawn on its own so that it turns to aim.
    ShipAntiAir,
    /// The SAM rack a ship carries, drawn on its own so that it turns to aim.
    ShipSam,
    /// A ball turret slung under an aircraft's nose, with two barrels: a gunship's or a
    /// transport's guns at the ground, which turn to what they fire at.
    ChinTurret,
    /// A small turret on an aircraft's back with two barrels, drawn on its own so that it turns
    /// to aim: its guns against other aircraft.
    DorsalTurret,
    /// A small gun on a pintle drum, drawn on its own so that it turns to aim: the land scout's
    /// and the combat engineer's.
    PintleGun,
    /// A broadleaf tree: a short trunk under a lumpy, rounded crown.
    Broadleaf,
    /// A palm: a leaning, ringed trunk under a crown of drooping fronds.
    Palm,
    /// A low, rounded bush, no trunk showing.
    Shrub,
    /// A dead tree: a bare trunk with a broken top and a few stubby limbs.
    Snag,
    /// A rounded, weathered boulder.
    Boulder,
    /// A flat, broken slab of stone.
    Slab,
    /// Ground cover (`render::cover`): a tuft of grass blades fanning out from the ground.
    GrassTuft,
    /// A few blades with blossoms on top, in the instance's hull color.
    Flower,
    /// A small stone.
    Pebble,
    /// A clump of reeds standing in the shallows, with dark heads, in the hull color.
    Reed,
    /// One of the four armored sides of a commander's drop pod (`render::planetfall`): a
    /// tapering plate along -y, hinged at its foot, that falls open outward once it lands.
    PodPetal,
    /// The drop pod's nose: a squat cap with a beacon, blown off as the pod opens.
    PodCap,
    /// A gull gliding over the coast (`render::life`): a white body, and long wings bent at the
    /// elbow, their tips in the trim color.
    Gull,
    /// Light from fire, a shot or a spark (`render::effects`): a ball drawn added onto what is
    /// behind it, brightest where it faces the eye and fading to nothing at its rim, so that
    /// overlapping glows run together. Stretched along a shot's flight, a glowing streak.
    Flare,
    /// The Survey Directorate's halo (`instances::build_unit_instances`): a thin ring of
    /// survey-white light floating over each of its units, with a tick in the team's color,
    /// turning slowly.
    Halo,
    /// The Survey Directorate's heavy tank (`survey_shape`): a sealed, round-cornered ceramic
    /// slab on gunmetal skirts that hide its tracks, with one band of the team's color.
    SurveyHeavyTankHull,
    /// Its turret: a round-cornered ceramic pod with gold foil down its flanks, a black-glass
    /// array face where a gun sight would be, and a long shrouded gun ringed with collars.
    SurveyHeavyTank,
    /// The Survey Directorate's medium tank hull: a narrower, longer sealed slab than its heavy tank's, on skirts.
    SurveyTankHull,
    /// Its turret: a small round-cornered pod with an array face and a shrouded gun.
    SurveyTank,
    /// The Directorate's walker legs: straight ceramic pillars with gunmetal knee shields and flat feet.
    SurveyBotLegs,
    /// The Directorate's light walker: a sealed pill of a body with an array face and a shrouded arm gun.
    SurveyBot,
    /// The Directorate's heavy walker legs: thick pillars with knee shields on broad feet.
    SurveyHeavyWalkerLegs,
    /// The Directorate's heavy walker: one wide sealed slab with an array face and two shrouded guns.
    SurveyHeavyWalker,
    /// The Directorate's light artillery hull: a small sealed slab on skirts.
    SurveyArtilleryHull,
    /// Its gun: a ceramic cradle pod and a long, thin barrel ringed with collars.
    SurveyArtillery,
    /// The Directorate's mobile anti-air hull: a long, narrow sealed sled on skirts.
    SurveyWheeledHull,
    /// Its guns: twin thin rails either side of a black-glass tracking array.
    SurveyTruckAntiAir,
    /// The Directorate's mobile flak hull: a long sealed slab on skirts.
    SurveyFlakHull,
    /// Its turret: a round ceramic tub, four thin barrels and a fixed black-glass array.
    SurveyFlakTurret,
    /// The Directorate's missile launcher hull: a long, narrow sealed sled.
    SurveyMissileTruck,
    /// Its launcher: a sealed ceramic box with a black-glass lid over the tubes.
    SurveyMissileRack,
    /// The Directorate's mobile shield hull: a short, wide sealed slab.
    SurveyShieldCarrier,
    /// Its emitter: stacked rings of light over a ceramic plinth.
    SurveyShieldEmitter,
    /// The Directorate's mobile heavy artillery hull: a long sealed slab.
    SurveyCasemateHull,
    /// Its gun: a round-cornered ceramic casemate and a very long collared barrel.
    SurveyHeavyArtillery,
    /// The Directorate's grenadier: a wide sealed body under a smooth four-tube launcher pod.
    SurveyGrenadierWalker,
    /// The Directorate's siege walker: a sealed body and one heavy shrouded gun.
    SurveySiegeWalker,
    /// The Directorate's engineer hull: a wide sealed slab on skirts.
    SurveyEngineerHull,
    /// The Directorate's combat engineer hull: a sealed slab behind a ceramic blade.
    SurveyCombatEngineerHull,
    /// The Directorate's land scout: a sealed sled under a turning black-glass array.
    SurveyLandScout,
    /// The Directorate's assault hovercraft hull: a sealed oval on a skirt that glows underneath.
    SurveyHoverHull,
    /// The Directorate's frigate: its hull sealed in ceramic, one smooth deckhouse and an array mast.
    SurveyFrigate,
    /// The Directorate's destroyer: a long, low sealed deckhouse with no funnels, and an array mast.
    SurveyDestroyer,
    /// The Directorate's cruiser: a sealed deckhouse, black-glass radar domes on its sponsons, and an array mast.
    SurveyCruiser,
    /// The Directorate's battleship: one great sealed citadel amidships under a tall array mast.
    SurveyBattleship,
    /// The Directorate's battlecruiser: a raked sealed tower, no funnels, and an array mast.
    SurveyBattlecruiser,
    /// The Directorate's attack submarine: a sealed ceramic hull and a smooth black-glass sail.
    SurveySubmarine,
    /// The Directorate's missile submarine: a sealed hull, a broad gold-foiled missile deck and a black-glass sail.
    SurveyMissileSubmarine,
    /// The Directorate's escort corvette: a sealed trimaran under a halo of shield emitters.
    SurveyEscortCorvette,
    /// The Directorate's torpedo boat: a sealed ceramic wedge with a black-glass canopy.
    SurveyTorpedoBoat,
    /// The Directorate's battleship turret: a ceramic drum with the team's band and shrouded guns.
    SurveyNavalTurret,
    /// The Directorate's deck gun: a ceramic drum with the team's band and an array face.
    SurveyDeckGun,
    /// The Directorate's ship anti-air gun, in ceramic.
    SurveyShipAntiAir,
    /// The Directorate's ship SAM rack, in ceramic.
    SurveyShipSam,
    /// The Directorate's laser turret, in ceramic with the team's band.
    SurveyLaserTurret,
    /// The Directorate's interceptor: a blended delta, no tail, a gold visor and a glowing engine slot.
    SurveyAircraft,
    /// The Directorate's air scout: a slim blended body on long straight wings, no tail.
    SurveyScout,
    /// The Directorate's bomber: a broad blended flying wing.
    SurveyBomber,
    /// The Directorate's air superiority fighter: a sharp blended arrowhead, no tail.
    SurveyAirSuperiority,
    /// The Directorate's fighter-bomber: a blended cranked delta.
    SurveyFighterBomber,
    /// The Directorate's torpedo bomber: a blended wing over a slung torpedo.
    SurveyTorpedoBomber,
    /// The Directorate's strategic bomber: a great sealed flying wing.
    SurveyStrategicBomber,
    /// The Directorate's spy plane: a black-glass blended wing.
    SurveySpyPlane,
    /// The Directorate's Gunship, sealed in ceramic where the shared one wears the team's color.
    SurveyGunship,
    /// The Directorate's HeavyGunship, sealed in ceramic where the shared one wears the team's color.
    SurveyHeavyGunship,
    /// The Directorate's Transport, sealed in ceramic where the shared one wears the team's color.
    SurveyTransport,
    /// The Directorate's TransportT2, sealed in ceramic where the shared one wears the team's color.
    SurveyTransportT2,
    /// The Directorate's TransportT3, sealed in ceramic where the shared one wears the team's color.
    SurveyTransportT3,
    /// The Directorate's ChinTurret, sealed in ceramic where the shared one wears the team's color.
    SurveyChinTurret,
    /// The Directorate's DorsalTurret, sealed in ceramic where the shared one wears the team's color.
    SurveyDorsalTurret,
    /// The Directorate's land factory: a floating ceramic disc under one great ring gate.
    SurveyFactory,
    /// The Directorate's T2 land factory: an oval disc under two ring gates and an array mast.
    SurveyFactoryT2,
    /// The Directorate's T3 land factory: a disc under three graduated ring gates.
    SurveyFactoryT3,
    /// The Directorate's T2 land support factory: a disc under one leaning ring gate and a lens pod.
    SurveyFactoryT2Support,
    /// The Directorate's T3 land support factory: a disc under two ring gates and two lens pods.
    SurveyFactoryT3Support,
    /// The Directorate's air factory: a floating disc under a lift ring held up on three pylons.
    SurveyAirFactory,
    /// The Directorate's T2 air factory: a lift ring over its pad, a second ring above, and a lens hangar.
    SurveyAirFactoryT2,
    /// The Directorate's T3 air factory: three stacked lift rings and an array mast.
    SurveyAirFactoryT3,
    /// The Directorate's T2 air support factory: a disc under a low lift ring and a lens pod.
    SurveyAirFactoryT2Support,
    /// The Directorate's T3 air support factory: a disc under a lift ring and four lens pods.
    SurveyAirFactoryT3Support,
    /// The Directorate's dock: two sealed arms either side of the slip, under one ring gate.
    SurveyNavalFactory,
    /// The Directorate's T2 dock: sealed arms under two ring gates and an array mast.
    SurveyNavalFactoryT2,
    /// The Directorate's T3 dock: sealed arms under three graduated ring gates.
    SurveyNavalFactoryT3,
    /// The Directorate's T2 naval support dock: sealed arms under one ring gate and a lens pod.
    SurveyNavalFactoryT2Support,
    /// The Directorate's T3 naval support dock: sealed arms under two ring gates and two lens pods.
    SurveyNavalFactoryT3Support,
    /// The Directorate's extractor: a low open collar round a glowing bore, a tripod over it
    /// holding a gold spindle that turns down into the deposit. Low, open, and turning.
    SurveyExtractor,
    /// The Directorate's T2 extractor: a wider collar, and a ring floating round the spindle.
    SurveyExtractorT2,
    /// The Directorate's T3 extractor: four legs, and two rings floating round the spindle.
    SurveyExtractorT3,
    /// The Directorate's generator: a tall caged column of light wrapped in a stack of floating
    /// rings that taper toward its crown. Tall, closed, and lit from inside.
    SurveyGenerator,
    /// The Directorate's T2 generator: a thicker column and four rings.
    SurveyGeneratorT2,
    /// The Directorate's T3 generator: the thickest, tallest column in four wide rings.
    SurveyGeneratorT3,
    /// A Directorate structure being raised: a flat ring of light round it, with four ceramic
    /// emitters on its rim that turn about it. Its sites have no scaffolding.
    SurveyRaiseRing,
    /// The plain concrete footing under a structure's foundation on a slope, down to the ground
    /// on the low side: as tall as it needs, with nothing on it to stretch.
    Footing,
}

impl Shape {
    pub const ALL: [Self; 236] = [
        Self::Cube,
        Self::Commander,
        Self::CommanderLegs,
        Self::Engineer,
        Self::EngineerHull,
        Self::Bot,
        Self::BotLegs,
        Self::HeavyWalkerLegs,
        Self::Tank,
        Self::TankHull,
        Self::Artillery,
        Self::ArtilleryHull,
        Self::Factory,
        Self::Extractor,
        Self::Generator,
        Self::Storage,
        Self::PointDefense,
        Self::PointDefenseBase,
        Self::Shell,
        Self::Missile,
        Self::Wreck,
        Self::Tree,
        Self::Rock,
        Self::ShieldGenerator,
        Self::MissileLauncher,
        Self::MissileDefense,
        Self::NukeSilo,
        Self::StrategicInterceptorSilo,
        Self::Radar,
        Self::StealthGenerator,
        Self::RigYard,
        Self::GeothermalPlant,
        Self::Fabricator,
        Self::Aircraft,
        Self::Bomber,
        Self::AntiAirGun,
        Self::Airfield,
        Self::Gunship,
        Self::StrategicBomber,
        Self::FlakGun,
        Self::SamLauncher,
        Self::ArtilleryGun,
        Self::NavalFactory,
        Self::Frigate,
        Self::Destroyer,
        Self::Cruiser,
        Self::Battleship,
        Self::Battlecruiser,
        Self::Submarine,
        Self::MissileSubmarine,
        Self::EscortCorvette,
        Self::FactoryT2,
        Self::FactoryT3,
        Self::AirFactory,
        Self::AirFactoryT2,
        Self::AirFactoryT3,
        Self::GeneratorT2,
        Self::GeneratorT3,
        Self::ExtractorT2,
        Self::ExtractorT3,
        Self::NavalFactoryT2,
        Self::NavalFactoryT3,
        Self::Scaffold,
        Self::Fireball,
        Self::Smoke,
        Self::Wake,
        Self::Scar,
        Self::AirSuperiority,
        Self::HeavyGunship,
        Self::LandScout,
        Self::GrenadierWalker,
        Self::ShieldEmitter,
        Self::HeavyWalker,
        Self::SiegeWalker,
        Self::TorpedoBoat,
        Self::HeavyPointDefense,
        Self::Wall,
        Self::Transport,
        Self::Scout,
        Self::FighterBomber,
        Self::TorpedoBomber,
        Self::Dome,
        Self::SelectionRing,
        Self::SelectionBox,
        Self::HeavyTankHull,
        Self::HeavyTank,
        Self::HoverHull,
        Self::WheeledHull,
        Self::HeavyArtillery,
        Self::MissileRack,
        Self::EnergyStorage,
        Self::Sonar,
        Self::DeepScan,
        Self::Apron,
        Self::MissileTruck,
        Self::ShieldCarrier,
        Self::CasemateHull,
        Self::CombatEngineerHull,
        Self::TruckAntiAir,
        Self::FlakTurret,
        Self::NavalTurret,
        Self::Beam,
        Self::Cable,
        Self::JunctionBox,
        Self::FactoryT2Support,
        Self::FactoryT3Support,
        Self::AirFactoryT2Support,
        Self::AirFactoryT3Support,
        Self::NavalFactoryT2Support,
        Self::NavalFactoryT3Support,
        Self::TorpedoLauncher,
        Self::TorpedoLauncherT2,
        Self::EngineerT2,
        Self::EngineerT3,
        Self::TransportT2,
        Self::TransportT3,
        Self::SpyPlane,
        Self::FieldRig,
        Self::FieldRigLegs,
        Self::RadarT2,
        Self::SonarT2,
        Self::SonarT3,
        Self::PointDefenseT2,
        Self::ArtilleryGunT3,
        Self::ShieldGeneratorT3,
        Self::FabricatorT3,
        Self::ArtilleryEmplacement,
        Self::FlakHull,
        Self::AntiAirMount,
        Self::PointDefenseBaseT2,
        Self::FlakPit,
        Self::SamOutriggers,
        Self::HeavyDefenseBase,
        Self::ArtilleryPad,
        Self::LaserTurret,
        Self::Round,
        Self::MuzzleFlash,
        Self::DeckGun,
        Self::ShipAntiAir,
        Self::ShipSam,
        Self::ChinTurret,
        Self::DorsalTurret,
        Self::PintleGun,
        Self::Broadleaf,
        Self::Palm,
        Self::Shrub,
        Self::Snag,
        Self::Boulder,
        Self::Slab,
        Self::GrassTuft,
        Self::Flower,
        Self::Pebble,
        Self::Reed,
        Self::PodPetal,
        Self::PodCap,
        Self::Gull,
        Self::Flare,
        Self::Halo,
        Self::SurveyHeavyTankHull,
        Self::SurveyHeavyTank,
        Self::SurveyTankHull,
        Self::SurveyTank,
        Self::SurveyBotLegs,
        Self::SurveyBot,
        Self::SurveyHeavyWalkerLegs,
        Self::SurveyHeavyWalker,
        Self::SurveyArtilleryHull,
        Self::SurveyArtillery,
        Self::SurveyWheeledHull,
        Self::SurveyTruckAntiAir,
        Self::SurveyFlakHull,
        Self::SurveyFlakTurret,
        Self::SurveyMissileTruck,
        Self::SurveyMissileRack,
        Self::SurveyShieldCarrier,
        Self::SurveyShieldEmitter,
        Self::SurveyCasemateHull,
        Self::SurveyHeavyArtillery,
        Self::SurveyGrenadierWalker,
        Self::SurveySiegeWalker,
        Self::SurveyEngineerHull,
        Self::SurveyCombatEngineerHull,
        Self::SurveyLandScout,
        Self::SurveyHoverHull,
        Self::SurveyFrigate,
        Self::SurveyDestroyer,
        Self::SurveyCruiser,
        Self::SurveyBattleship,
        Self::SurveyBattlecruiser,
        Self::SurveySubmarine,
        Self::SurveyMissileSubmarine,
        Self::SurveyEscortCorvette,
        Self::SurveyTorpedoBoat,
        Self::SurveyNavalTurret,
        Self::SurveyDeckGun,
        Self::SurveyShipAntiAir,
        Self::SurveyShipSam,
        Self::SurveyLaserTurret,
        Self::SurveyAircraft,
        Self::SurveyScout,
        Self::SurveyBomber,
        Self::SurveyAirSuperiority,
        Self::SurveyFighterBomber,
        Self::SurveyTorpedoBomber,
        Self::SurveyStrategicBomber,
        Self::SurveySpyPlane,
        Self::SurveyGunship,
        Self::SurveyHeavyGunship,
        Self::SurveyTransport,
        Self::SurveyTransportT2,
        Self::SurveyTransportT3,
        Self::SurveyChinTurret,
        Self::SurveyDorsalTurret,
        Self::SurveyFactory,
        Self::SurveyFactoryT2,
        Self::SurveyFactoryT3,
        Self::SurveyFactoryT2Support,
        Self::SurveyFactoryT3Support,
        Self::SurveyAirFactory,
        Self::SurveyAirFactoryT2,
        Self::SurveyAirFactoryT3,
        Self::SurveyAirFactoryT2Support,
        Self::SurveyAirFactoryT3Support,
        Self::SurveyNavalFactory,
        Self::SurveyNavalFactoryT2,
        Self::SurveyNavalFactoryT3,
        Self::SurveyNavalFactoryT2Support,
        Self::SurveyNavalFactoryT3Support,
        Self::SurveyExtractor,
        Self::SurveyExtractorT2,
        Self::SurveyExtractorT3,
        Self::SurveyGenerator,
        Self::SurveyGeneratorT2,
        Self::SurveyGeneratorT3,
        Self::SurveyRaiseRing,
        Self::Footing,
    ];
    pub const COUNT: usize = Self::ALL.len();

    /// A fixed-wing aircraft's main wing. From above, sweep tells the role: fighters' wings
    /// sweep well back, bombers' are nearly straight, and the fighter-bomber's are between.
    pub fn main_wing(self) -> Option<Wing> {
        let wing = |root_x, tip_x, root_chord, tip_chord, half_thickness, z| Some(Wing { root_x, tip_x, root_chord, tip_chord, half_thickness, z });
        match self {
            Self::Aircraft => wing(0.07, 0.5, [-0.42, 0.18], [-0.42, -0.3], [0.025, 0.006], -0.01),
            Self::AirSuperiority => wing(0.06, 0.36, [-0.46, 0.1], [-0.46, -0.38], [0.022, 0.006], 0.0),
            Self::FighterBomber => wing(0.08, 0.47, [-0.3, 0.14], [-0.2, -0.07], [0.022, 0.006], -0.01),
            Self::Bomber => wing(0.12, 0.5, [-0.06, 0.2], [0.0, 0.14], [0.03, 0.008], 0.02),
            Self::TorpedoBomber => wing(0.05, 0.5, [-0.06, 0.12], [-0.03, 0.07], [0.025, 0.008], 0.03),
            Self::StrategicBomber => wing(0.08, 0.5, [-0.12, 0.13], [-0.04, 0.07], [0.03, 0.008], 0.0),
            _ => None,
        }
    }

    /// Whether the shape throws a shadow on the ground. Markers, see-through domes, and shells
    /// too small to see do not.
    pub const fn casts_shadow(self) -> bool {
        !matches!(
            self,
            Self::Dome
                | Self::SelectionRing
                | Self::SelectionBox
                | Self::Shell
                | Self::Round
                | Self::Fireball
                | Self::MuzzleFlash
                | Self::Smoke
                | Self::Wake
                | Self::Scar
                | Self::GrassTuft
                | Self::Flower
                | Self::Pebble
                | Self::Reed
                | Self::Gull
                | Self::Flare
                | Self::Halo
                | Self::SurveyRaiseRing
                | Self::Apron
                | Self::Footing
                | Self::Beam
                | Self::Cable
        )
    }

    /// How the shape weathers (`motion::WEAR_SHIFT`, `fs_unit`): not at all for nature,
    /// effects, markers and shots; panel seams only for aircraft and ships' guns; seams with
    /// dust and mud up the lower hull for land units and structures; seams with a dark band
    /// and rust streaks at the waterline for ships.
    pub const fn wear(self) -> u32 {
        match self {
            Self::Cube
            | Self::Shell
            | Self::Missile
            | Self::Wreck
            | Self::Tree
            | Self::Rock
            | Self::Scaffold
            | Self::SurveyRaiseRing
            | Self::Fireball
            | Self::Smoke
            | Self::Wake
            | Self::Scar
            | Self::Dome
            | Self::SelectionRing
            | Self::SelectionBox
            | Self::Apron
            | Self::Footing
            | Self::Beam
            | Self::Cable
            | Self::Round
            | Self::MuzzleFlash
            | Self::Broadleaf
            | Self::Palm
            | Self::Shrub
            | Self::Snag
            | Self::Boulder
            | Self::Slab
            | Self::GrassTuft
            | Self::Flower
            | Self::Pebble
            | Self::Reed
            | Self::Gull
            | Self::Flare
            | Self::Halo => wear::NONE,
            Self::Aircraft
            | Self::Bomber
            | Self::Gunship
            | Self::StrategicBomber
            | Self::AirSuperiority
            | Self::HeavyGunship
            | Self::Transport
            | Self::TransportT2
            | Self::TransportT3
            | Self::Scout
            | Self::FighterBomber
            | Self::TorpedoBomber
            | Self::SpyPlane
            | Self::ChinTurret
            | Self::DorsalTurret
            | Self::NavalTurret
            | Self::DeckGun
            | Self::ShipAntiAir
            | Self::ShipSam
            | Self::SurveyNavalTurret
            | Self::SurveyDeckGun
            | Self::SurveyAircraft
            | Self::SurveyScout
            | Self::SurveyBomber
            | Self::SurveyAirSuperiority
            | Self::SurveyFighterBomber
            | Self::SurveyTorpedoBomber
            | Self::SurveyStrategicBomber
            | Self::SurveySpyPlane
            | Self::SurveyGunship
            | Self::SurveyHeavyGunship
            | Self::SurveyTransport
            | Self::SurveyTransportT2
            | Self::SurveyTransportT3
            | Self::SurveyChinTurret
            | Self::SurveyDorsalTurret
            | Self::SurveyShipAntiAir
            | Self::SurveyShipSam => wear::SEAMS,
            _ if self.leaves_wake() => wear::SEA,
            _ => wear::GROUND,
        }
    }

    /// Whether its action is how far open its doors are, rather than recoil or work: the
    /// strategic missile silo's, which open for each launch.
    pub const fn has_doors(self) -> bool {
        matches!(self, Self::NukeSilo)
    }

    /// Where smoke or steam leaves a structure's stacks and towers, in its shape's own space,
    /// with how wide the opening is, as a share of the shape's width: a factory's stacks smoke
    /// while it builds, and a power plant's cooling towers steam all the time.
    pub const fn vents(self) -> &'static [Vent] {
        const fn smoke(x: f32, y: f32, z: f32, radius: f32) -> Vent {
            Vent { at: [x, y, z], radius, steam: false }
        }
        const fn steam(x: f32, y: f32, z: f32, radius: f32) -> Vent {
            Vent { at: [x, y, z], radius, steam: true }
        }
        const FACTORY: &[Vent] = &[smoke(-0.36, 0.43, 0.42, 0.04)];
        const FACTORY_T2: &[Vent] = &[smoke(-0.38, 0.42, 0.48, 0.045), smoke(0.38, 0.42, 0.48, 0.045)];
        const GENERATOR: &[Vent] = &[steam(0.24, 0.0, 0.47, 0.17)];
        const GENERATOR_T2: &[Vent] = &[steam(-0.25, 0.0, 0.5, 0.18), steam(0.25, 0.0, 0.5, 0.18)];
        const GENERATOR_T3: &[Vent] = &[
            steam(-0.33, -0.33, 0.15, 0.06),
            steam(0.33, -0.33, 0.15, 0.06),
            steam(-0.33, 0.33, 0.15, 0.06),
            steam(0.33, 0.33, 0.15, 0.06),
        ];
        const GEOTHERMAL_PLANT: &[Vent] = &[steam(-0.22, -0.15, 0.5, 0.06), steam(0.22, -0.15, 0.5, 0.06), steam(0.0, 0.25, 0.5, 0.06)];
        match self {
            Self::Factory => FACTORY,
            Self::FactoryT2 => FACTORY_T2,
            Self::Generator => GENERATOR,
            Self::GeneratorT2 => GENERATOR_T2,
            Self::GeneratorT3 => GENERATOR_T3,
            Self::GeothermalPlant => GEOTHERMAL_PLANT,
            _ => &[],
        }
    }

    /// How many turns a second the shape's spinning parts make, if it has any.
    pub const fn spin_rate(self) -> Option<f32> {
        match self {
            Self::Gunship | Self::SurveyGunship => Some(2.2),
            Self::Transport | Self::TransportT2 | Self::SurveyTransport | Self::SurveyTransportT2 => Some(1.8),
            Self::TransportT3 | Self::SurveyTransportT3 => Some(1.5),
            Self::HeavyGunship | Self::SurveyHeavyGunship => Some(1.7),
            Self::Radar | Self::RadarT2 => Some(0.25),
            Self::AirFactoryT3 => Some(0.3),
            // Cranes run along their rails and back while a factory builds.
            Self::FactoryT2 => Some(0.07),
            Self::FactoryT3 => Some(0.09),
            Self::LandScout | Self::SurveyLandScout => Some(0.6),
            Self::FlakTurret => Some(0.5),
            // The extractor's pump nods as it works.
            Self::Extractor => Some(0.35),
            // A Directorate halo sweeps round once in eight seconds, as an instrument scanning.
            Self::Halo => Some(0.125),
            // A Directorate extractor's spindle bores steadily; a generator's rings turn slowly.
            Self::SurveyExtractor | Self::SurveyExtractorT2 | Self::SurveyExtractorT3 => Some(0.4),
            Self::SurveyGenerator | Self::SurveyGeneratorT2 | Self::SurveyGeneratorT3 => Some(0.15),
            // The emitters round a rising Directorate structure circle it (`RAISE_RING_TURNS`).
            Self::SurveyRaiseRing => Some(0.2),
            _ => None,
        }
    }

    /// For a factory, how high the floor of its bay is, as a share of its height: where what it
    /// builds stands while it is built. A dock builds ships afloat, at its foot.
    pub const fn bay_floor(self) -> Option<f32> {
        match self {
            Self::Factory | Self::FactoryT2 | Self::FactoryT3 | Self::FactoryT2Support | Self::FactoryT3Support => Some(0.06),
            Self::SurveyFactory | Self::SurveyFactoryT2 | Self::SurveyFactoryT3 | Self::SurveyFactoryT2Support | Self::SurveyFactoryT3Support => Some(0.06),
            Self::AirFactory | Self::AirFactoryT2 | Self::AirFactoryT3 | Self::AirFactoryT2Support | Self::AirFactoryT3Support => Some(0.07),
            Self::SurveyAirFactory | Self::SurveyAirFactoryT2 | Self::SurveyAirFactoryT3 | Self::SurveyAirFactoryT2Support | Self::SurveyAirFactoryT3Support => Some(0.07),
            Self::NavalFactory | Self::NavalFactoryT2 | Self::NavalFactoryT3 | Self::NavalFactoryT2Support | Self::NavalFactoryT3Support => Some(0.0),
            Self::SurveyNavalFactory | Self::SurveyNavalFactoryT2 | Self::SurveyNavalFactoryT3 | Self::SurveyNavalFactoryT2Support | Self::SurveyNavalFactoryT3Support => Some(0.0),
            _ => None,
        }
    }

    /// Whether the shape is a hull that leaves a wake behind it on the water.
    pub const fn leaves_wake(self) -> bool {
        matches!(
            self,
            Self::Frigate | Self::Destroyer | Self::Cruiser | Self::Battleship | Self::Battlecruiser | Self::Submarine | Self::MissileSubmarine | Self::EscortCorvette | Self::TorpedoBoat
                | Self::SurveyFrigate | Self::SurveyDestroyer | Self::SurveyCruiser | Self::SurveyBattleship | Self::SurveyBattlecruiser | Self::SurveySubmarine | Self::SurveyMissileSubmarine | Self::SurveyEscortCorvette | Self::SurveyTorpedoBoat
        )
    }

    /// Whether the shape runs on tracks, and leaves their marks on the ground behind it.
    pub const fn leaves_tracks(self) -> bool {
        matches!(self, Self::TankHull | Self::HeavyTankHull | Self::SurveyHeavyTankHull | Self::SurveyTankHull | Self::SurveyArtilleryHull | Self::SurveyEngineerHull | Self::SurveyCasemateHull | Self::SurveyCombatEngineerHull | Self::SurveyFlakHull | Self::ArtilleryHull | Self::EngineerHull | Self::CasemateHull | Self::CombatEngineerHull | Self::FlakHull)
    }

    /// Whether the shape is a pair of legs, which swing as the unit walks.
    pub const fn walks(self) -> bool {
        matches!(self, Self::CommanderLegs | Self::BotLegs | Self::HeavyWalkerLegs | Self::FieldRigLegs | Self::SurveyBotLegs | Self::SurveyHeavyWalkerLegs)
    }

    /// How long a walker's legs are, from hip to sole, as a share of its size: its stride is
    /// as long as a planted foot sweeps under it (`stride_share`).
    pub const fn leg_length(self) -> f32 {
        match self {
            Self::CommanderLegs | Self::FieldRigLegs => 0.38,
            _ => 0.45,
        }
    }

    /// A walker's stride, as a share of its size: two sweeps of a planted foot, from `SWING_ANGLE`
    /// ahead of its hip to as far behind, which the shader's gait keeps it on the ground for.
    /// The shape a faction draws in place of a shared one (`instances::style`): the Survey
    /// Directorate's own models, where it has them.
    pub const fn survey_shape(self) -> Self {
        match self {
            Self::HeavyTankHull => Self::SurveyHeavyTankHull,
            Self::HeavyTank => Self::SurveyHeavyTank,
            Self::TankHull => Self::SurveyTankHull,
            Self::Tank => Self::SurveyTank,
            Self::BotLegs => Self::SurveyBotLegs,
            Self::Bot => Self::SurveyBot,
            Self::HeavyWalkerLegs => Self::SurveyHeavyWalkerLegs,
            Self::HeavyWalker => Self::SurveyHeavyWalker,
            Self::ArtilleryHull => Self::SurveyArtilleryHull,
            Self::Artillery => Self::SurveyArtillery,
            Self::WheeledHull => Self::SurveyWheeledHull,
            Self::TruckAntiAir => Self::SurveyTruckAntiAir,
            Self::FlakHull => Self::SurveyFlakHull,
            Self::FlakTurret => Self::SurveyFlakTurret,
            Self::MissileTruck => Self::SurveyMissileTruck,
            Self::MissileRack => Self::SurveyMissileRack,
            Self::ShieldCarrier => Self::SurveyShieldCarrier,
            Self::ShieldEmitter => Self::SurveyShieldEmitter,
            Self::CasemateHull => Self::SurveyCasemateHull,
            Self::HeavyArtillery => Self::SurveyHeavyArtillery,
            Self::GrenadierWalker => Self::SurveyGrenadierWalker,
            Self::SiegeWalker => Self::SurveySiegeWalker,
            Self::EngineerHull => Self::SurveyEngineerHull,
            Self::CombatEngineerHull => Self::SurveyCombatEngineerHull,
            Self::LandScout => Self::SurveyLandScout,
            Self::HoverHull => Self::SurveyHoverHull,
            Self::Frigate => Self::SurveyFrigate,
            Self::Destroyer => Self::SurveyDestroyer,
            Self::Cruiser => Self::SurveyCruiser,
            Self::Battleship => Self::SurveyBattleship,
            Self::Battlecruiser => Self::SurveyBattlecruiser,
            Self::Submarine => Self::SurveySubmarine,
            Self::MissileSubmarine => Self::SurveyMissileSubmarine,
            Self::EscortCorvette => Self::SurveyEscortCorvette,
            Self::TorpedoBoat => Self::SurveyTorpedoBoat,
            Self::NavalTurret => Self::SurveyNavalTurret,
            Self::DeckGun => Self::SurveyDeckGun,
            Self::ShipAntiAir => Self::SurveyShipAntiAir,
            Self::ShipSam => Self::SurveyShipSam,
            Self::LaserTurret => Self::SurveyLaserTurret,
            Self::Aircraft => Self::SurveyAircraft,
            Self::Scout => Self::SurveyScout,
            Self::Bomber => Self::SurveyBomber,
            Self::AirSuperiority => Self::SurveyAirSuperiority,
            Self::FighterBomber => Self::SurveyFighterBomber,
            Self::TorpedoBomber => Self::SurveyTorpedoBomber,
            Self::StrategicBomber => Self::SurveyStrategicBomber,
            Self::SpyPlane => Self::SurveySpyPlane,
            Self::Gunship => Self::SurveyGunship,
            Self::HeavyGunship => Self::SurveyHeavyGunship,
            Self::Transport => Self::SurveyTransport,
            Self::TransportT2 => Self::SurveyTransportT2,
            Self::TransportT3 => Self::SurveyTransportT3,
            Self::ChinTurret => Self::SurveyChinTurret,
            Self::DorsalTurret => Self::SurveyDorsalTurret,
            Self::Factory => Self::SurveyFactory,
            Self::FactoryT2 => Self::SurveyFactoryT2,
            Self::FactoryT3 => Self::SurveyFactoryT3,
            Self::FactoryT2Support => Self::SurveyFactoryT2Support,
            Self::FactoryT3Support => Self::SurveyFactoryT3Support,
            Self::AirFactory => Self::SurveyAirFactory,
            Self::AirFactoryT2 => Self::SurveyAirFactoryT2,
            Self::AirFactoryT3 => Self::SurveyAirFactoryT3,
            Self::AirFactoryT2Support => Self::SurveyAirFactoryT2Support,
            Self::AirFactoryT3Support => Self::SurveyAirFactoryT3Support,
            Self::NavalFactory => Self::SurveyNavalFactory,
            Self::NavalFactoryT2 => Self::SurveyNavalFactoryT2,
            Self::NavalFactoryT3 => Self::SurveyNavalFactoryT3,
            Self::NavalFactoryT2Support => Self::SurveyNavalFactoryT2Support,
            Self::NavalFactoryT3Support => Self::SurveyNavalFactoryT3Support,
            Self::Extractor => Self::SurveyExtractor,
            Self::ExtractorT2 => Self::SurveyExtractorT2,
            Self::ExtractorT3 => Self::SurveyExtractorT3,
            Self::Generator => Self::SurveyGenerator,
            Self::GeneratorT2 => Self::SurveyGeneratorT2,
            Self::GeneratorT3 => Self::SurveyGeneratorT3,
            other => other,
        }
    }

    pub fn stride_share(self) -> f32 {
        4.0 * self.leg_length() * SWING_ANGLE.sin()
    }
}

/// What a part of a shape is made of, which decides its color.
#[repr(u32)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Material {
    /// The team's color, and the instance's only color for shapes that are not painted.
    #[default]
    Trim = 0,
    /// The body: grey armor, colored a little by what the unit is.
    Hull = 1,
    /// Dark gunmetal, for guns, tracks, legs, and masts.
    Metal = 2,
    /// Lit from inside: engines, emitters, and cores. Never shaded.
    Glow = 3,
    /// Recessed armor: the body's color darkened, for hatches, vents, and panel insets.
    Panel = 4,
    /// Cockpit canopies, bridge windows, and vision slits: dark, tinted, and shiny.
    Glass = 5,
    /// Fire: lit from inside as glow is, but white-hot where it faces the eye and deep red at its
    /// rim, churning, so that a fireball reads as a billow rather than a flat disc.
    Fire = 6,
}

/// A pair of wings, as `MeshBuilder::wings` draws them: from `root_x` out to `tip_x` either
/// side, each chord `[trailing edge, leading edge]` along Y.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Wing {
    pub root_x: f32,
    pub tip_x: f32,
    pub root_chord: [f32; 2],
    pub tip_chord: [f32; 2],
    pub half_thickness: [f32; 2],
    pub z: f32,
}

impl Wing {
    /// How far back the leading edge sweeps from straight across, in degrees.
    pub fn sweep_degrees(&self) -> f32 {
        (self.root_chord[1] - self.tip_chord[1]).atan2(self.tip_x - self.root_x).to_degrees()
    }
}

impl Material {
    pub const ALL: [Self; 6] = [Self::Trim, Self::Hull, Self::Metal, Self::Glow, Self::Panel, Self::Glass];
}

/// How a part moves, as flags above a vertex's material. Each moves about the vertex's pivot,
/// driven by the instance's phase (the hull color's last byte) or action (the glow's last byte).
/// An engineer's arms, in its shape's own space: how far apart side by side, where each turns at
/// its shoulder and its elbow, and the tip of the tool at its end that its beam leaves from, as
/// (forward, up). The shader's `ENGINEER_SHOULDER` matches.
pub const ENGINEER_ARM_SPACING: f32 = 0.12;
pub const ENGINEER_SHOULDER: [f32; 2] = [-0.12, 0.06];
pub const ENGINEER_ELBOW: [f32; 2] = [0.12, 0.36];
pub const ENGINEER_TOOL_TIP: [f32; 2] = [0.38, 0.18];
/// How far an engineer's arm is folded when stowed, in radians, at the shoulder (back over its
/// hull) and at the elbow (the forearm folded down along the upper arm). The shader's match.
pub const ENGINEER_FOLD: [f32; 2] = [1.75, -1.85];

/// Where the tip of the tool on the end of each of an engineer's `arms` arms is, in its shape's
/// own space, with its arms reached out by `reach`, from 0 for stowed to 1, as the shader folds them.
pub fn engineer_tool_tips(arms: usize, reach: f32) -> impl Iterator<Item = [f32; 3]> {
    let fold = 1.0 - reach.clamp(0.0, 1.0);
    let turn = |point: [f32; 2], pivot: [f32; 2], angle: f32| {
        let (sin, cos) = angle.sin_cos();
        let arm = [point[0] - pivot[0], point[1] - pivot[1]];
        [pivot[0] + arm[0] * cos - arm[1] * sin, pivot[1] + arm[0] * sin + arm[1] * cos]
    };
    let tip = turn(turn(ENGINEER_TOOL_TIP, ENGINEER_ELBOW, fold * ENGINEER_FOLD[1]), ENGINEER_SHOULDER, fold * ENGINEER_FOLD[0]);
    (0..arms).map(move |index| [(index as f32 - (arms as f32 - 1.0) * 0.5) * ENGINEER_ARM_SPACING, tip[0], tip[1]])
}

/// Where a commander's build beam leaves it, in its shape's own space: the emitter on its left forearm.
pub const COMMANDER_TOOL_TIP: [f32; 3] = [-0.37, 0.34, -0.02];
/// Where a field rig's build beam leaves it: the tip of the tool arm on its left.
pub const FIELD_RIG_TOOL_TIP: [f32; 3] = [-0.22, 0.38, 0.05];

/// How far a leg swings either way of straight down, in radians: the shader's match.
pub const SWING_ANGLE: f32 = 0.45;
/// How high a foot lifts at the middle of its swing forward, as a share of its leg, and how
/// much less of that its hip and thigh lift: the shader's match.
pub const FOOT_LIFT: f32 = 0.22;

pub mod motion {
    /// Turns about the vertical line through the pivot, once per phase.
    pub const SPIN: u32 = 1 << 8;
    /// A leg, swinging about the hip at the pivot, forward on one side as it goes back on the
    /// other, through one stride per phase.
    pub const SWING: u32 = 1 << 9;
    /// A gun barrel, kicked back along -Y as it fires, by the action.
    pub const RECOIL: u32 = 1 << 10;
    /// A muzzle flash, which shows about the pivot only just after firing.
    pub const FLASH: u32 = 1 << 11;
    /// Glows fully only while the unit is at work, and dimly when idle.
    pub const PULSE: u32 = 1 << 12;
    /// A door leaf, slid by the action, from shut at 0 to its pivot's offset at 1: for a door,
    /// the pivot is the way it slides and how far, not a point.
    pub const DOOR: u32 = 1 << 13;
    /// An engineer's upper arm, folded back about its shoulder, the pivot, by one less the
    /// instance's reach: stowed at 0, reached out at 1.
    pub const ARM: u32 = 1 << 14;
    /// An engineer's forearm, folded about its elbow, the pivot, and then with the upper arm
    /// about the shoulder (`ENGINEER_SHOULDER`), by one less the instance's reach.
    pub const FOREARM: u32 = 1 << 15;
    /// A track or a wheel, its links or tread crawling along the shape's length by how far its
    /// side of the vehicle has driven (`render::ride`): the left side's (x below 0) or the right's.
    pub const TREAD: u32 = 1 << 16;
    /// A tree or bush, bending with the wind from its foot, the pivot: the higher up, the
    /// further, in the gusts the grass shows (`vs_unit`).
    pub const SWAY: u32 = 1 << 17;
    /// How far up the two bits sit that hold how the shape weathers (`Shape::wear`).
    pub const WEAR_SHIFT: u32 = 18;
    /// A crane or hoist, run along its rails while the structure works and back again, through
    /// one trip out and back per phase: the pivot is the way it runs and how far.
    pub const SLIDE: u32 = 1 << 20;
    /// The bits that hold the material.
    pub const MATERIAL_MASK: u32 = 0xff;
    /// How far up the top byte holds how open the vertex is to the sky: 255 for nothing in
    /// the way, less where other parts of the shape, or the ground, crowd it.
    pub const OPENNESS_SHIFT: u32 = 24;
}

/// How far the tier 2 factory's bridge crane, and the tier 3 factory's hoists, run along their
/// rails while the factory builds, as a share of its width (`motion::SLIDE`).
const FACTORY_T2_CRANE_RUN: f32 = 0.42;
const FACTORY_T3_HOIST_RUN: f32 = 0.24;

/// A stack or a cooling tower's mouth on a structure (`Shape::vents`): where it is, in the
/// shape's own space, how wide, as a share of the shape's width, and whether it sends up steam
/// all the time or smoke only while the structure works.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Vent {
    pub at: [f32; 3],
    pub radius: f32,
    pub steam: bool,
}

/// How a shape weathers, in the two bits at `motion::WEAR_SHIFT`: the shader's match.
pub mod wear {
    pub const NONE: u32 = 0;
    pub const GROUND: u32 = 1;
    pub const SEA: u32 = 2;
    pub const SEAMS: u32 = 3;
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// A `Material` in the low byte, with any `motion` flags above it.
    pub material: u32,
    /// The point a moving part moves about.
    pub pivot: [f32; 3],
}

#[derive(Default)]
struct MeshBuilder {
    vertices: Vec<MeshVertex>,
    indices: Vec<u32>,
    /// What the parts added next are made of.
    material: Material,
    /// How the parts added next move, and about where.
    motion: u32,
    pivot: Vec3,
    /// Whether large faces are cut into grids, for shapes shaded where their parts meet.
    subdivide: bool,
    /// How far each side of a box drawn now leans in, as a share of its height (`ARMOR_SLOPE`),
    /// or zero for upright boxes.
    slope: f32,
    /// The muzzles of the guns and launchers drawn so far, where shots leave them.
    muzzles: Vec<Muzzle>,
    /// The pivot of the barrel drawn last, which its muzzle is raised and lowered about.
    barrel_pivot: Option<Vec3>,
    /// Which of its unit's weapons the muzzles drawn next belong to, for a shape that carries
    /// more than one: 0 for the main one, then the extra ones in order.
    weapon: u8,
    /// What parts painted in the team's color are made of instead, if anything: the Survey
    /// Directorate's models reuse shared parts with ceramic in place of team paint.
    trim_as: Option<Material>,
}

/// Where a shot leaves a shape: the tip of a barrel, or the mouth of a launcher, in the shape's
/// own box. Drawing only: the simulation fires from the top of its unit, and a shot is drawn
/// leaving its muzzle instead (`render::instances`), with a flash and smoke there
/// (`render::effects`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Muzzle {
    pub at: [f32; 3],
    /// What its barrel turns about as it is raised (`motion::RECOIL`'s pivot): the muzzle
    /// itself, for one that is not raised.
    pub hinge: [f32; 3],
    /// How wide its bore is, as a share of the box, which sizes its flash.
    pub bore: f32,
    /// Which of its unit's weapons fires from it: 0 for the main one, then the extra ones.
    pub weapon: u8,
}

impl Muzzle {
    /// How steeply it points as modeled, in radians of the shape's own space: zero for level.
    pub fn modeled_pitch(&self) -> f32 {
        let (along, up) = (self.at[1] - self.hinge[1], self.at[2] - self.hinge[2]);
        if along.abs() + up.abs() < 1e-6 {
            0.0
        } else {
            up.atan2(along.max(1e-6))
        }
    }

    /// Where it is with its barrel raised by `pitch` radians about its hinge, as the shader
    /// raises it (`animate`, for `motion::RECOIL`).
    pub fn raised(&self, pitch: f32) -> [f32; 3] {
        let (sin, cos) = pitch.sin_cos();
        let (along, up) = (self.at[1] - self.hinge[1], self.at[2] - self.hinge[2]);
        [
            self.at[0],
            self.hinge[1] + along * cos - up * sin,
            self.hinge[2] + along * sin + up * cos,
        ]
    }
}

impl MeshBuilder {
    fn paint(&mut self, material: Material) {
        self.material = match (material, self.trim_as) {
            (Material::Trim, Some(instead)) => instead,
            _ => material,
        };
    }

    /// Draws `draw` with ceramic in place of the team's color (`trim_as`).
    fn sealed(&mut self, draw: impl FnOnce(&mut Self)) {
        let before = self.trim_as.replace(Material::Hull);
        draw(self);
        self.trim_as = before;
    }

    /// Adds the parts `draw` makes as moving parts, then goes back to still ones.
    fn moving(&mut self, motion: u32, pivot: [f32; 3], draw: impl FnOnce(&mut Self)) {
        if motion & motion::RECOIL != 0 {
            self.barrel_pivot = Some(Vec3::from(pivot));
        }
        let (before, before_pivot) = (self.motion, self.pivot);
        self.motion = motion;
        self.pivot = Vec3::from(pivot);
        draw(self);
        self.motion = before;
        self.pivot = before_pivot;
    }

    /// A low-poly ball, from pole to pole in `rings` bands of `sides` faces.
    fn ball(&mut self, center: [f32; 3], radius: f32, sides: usize, rings: usize) {
        let (sides, rings) = (round_sides(sides, radius), round_sides(rings * 2, radius) / 2);
        let middle = Vec3::from(center);
        let at = |ring: usize, side: usize| {
            let up = -std::f32::consts::FRAC_PI_2 + ring as f32 / rings as f32 * std::f32::consts::PI;
            let around = 0.3 + side as f32 / sides as f32 * std::f32::consts::TAU;
            middle + Vec3::new(up.cos() * around.cos(), up.cos() * around.sin(), up.sin()) * radius
        };
        for ring in 0..rings {
            for side in 0..sides {
                let next = (side + 1) % sides;
                if ring == 0 {
                    self.face(&[at(0, 0), at(1, next), at(1, side)], middle);
                } else if ring + 1 == rings {
                    self.face(&[at(ring, side), at(ring, next), at(rings, 0)], middle);
                } else {
                    self.face(&[at(ring, side), at(ring, next), at(ring + 1, next), at(ring + 1, side)], middle);
                }
            }
        }
    }

    /// A gun's muzzle, at the tip of the barrel drawn last, `half` as wide as its flash. The
    /// flash itself, and the smoke after it, are effects drawn where the muzzle is as it fires
    /// (`render::effects`): a block of glow in the model could not follow a barrel raised to
    /// aim, nor drift off as smoke does.
    fn flash(&mut self, at: [f32; 3], half: f32) {
        let hinge = self.barrel_pivot.map_or(at, |pivot| pivot.to_array());
        self.muzzles.push(Muzzle {
            at,
            hinge,
            bore: half,
            weapon: self.weapon,
        });
    }

    /// The mouth of a launcher or tube, which a missile or torpedo leaves from, `half` as wide
    /// as the smoke it throws out, not raised to aim.
    fn launcher_mouth(&mut self, at: [f32; 3], half: f32) {
        self.muzzles.push(Muzzle {
            at,
            hinge: at,
            bore: half,
            weapon: self.weapon,
        });
    }

    /// Adds a flat, convex polygon facing away from `part_center`.
    fn face(&mut self, points: &[Vec3], part_center: Vec3) {
        let face_center = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let mut normal = Vec3::ZERO;
        for index in 1..points.len() - 1 {
            normal = (points[index] - points[0]).cross(points[index + 1] - points[0]);
            if normal.length_squared() > 1e-10 {
                break;
            }
        }
        let normal = normal.normalize_or_zero();
        let flipped = normal.dot(face_center - part_center) < 0.0;
        let normal = if flipped { -normal } else { normal };
        let base = self.vertices.len() as u32;
        let vertex = |point: Vec3| MeshVertex {
            position: point.to_array(),
            normal: normal.to_array(),
            material: self.material as u32 | self.motion | (255 << motion::OPENNESS_SHIFT),
            pivot: self.pivot.to_array(),
        };
        // A large four-sided face is cut into a grid, so that the shading baked into its
        // vertices where parts meet can show across it, not only at its corners.
        if let (&[p0, p1, p2, p3], true) = (points, self.subdivide) {
            let across = ((p1 - p0).length().max((p2 - p3).length()) / SUBDIVIDE_EDGE).ceil().max(1.0) as u32;
            let along = ((p3 - p0).length().max((p2 - p1).length()) / SUBDIVIDE_EDGE).ceil().max(1.0) as u32;
            if across * along > 1 {
                for j in 0..=along {
                    let v = j as f32 / along as f32;
                    for i in 0..=across {
                        let u = i as f32 / across as f32;
                        let point = (p0 * (1.0 - u) + p1 * u) * (1.0 - v) + (p3 * (1.0 - u) + p2 * u) * v;
                        self.vertices.push(vertex(point));
                    }
                }
                let at = |i: u32, j: u32| base + j * (across + 1) + i;
                for j in 0..along {
                    for i in 0..across {
                        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                        if flipped {
                            self.indices.extend_from_slice(&[a, c, b, a, d, c]);
                        } else {
                            self.indices.extend_from_slice(&[a, b, c, a, c, d]);
                        }
                    }
                }
                return;
            }
        }
        for point in points {
            self.vertices.push(vertex(*point));
        }
        for index in 1..points.len() as u32 - 1 {
            let (second, third) = if flipped { (index + 1, index) } else { (index, index + 1) };
            self.indices.extend_from_slice(&[base, base + second, base + third]);
        }
    }

    /// Adds a six-sided solid from its bottom four corners and top four corners, in the same order.
    fn cuboid(&mut self, bottom: [Vec3; 4], top: [Vec3; 4]) {
        let center = (bottom.iter().chain(&top).copied().sum::<Vec3>()) / 8.0;
        self.face(&bottom, center);
        self.face(&top, center);
        for index in 0..4 {
            let next = (index + 1) % 4;
            self.face(&[bottom[index], bottom[next], top[next], top[index]], center);
        }
    }

    fn block(&mut self, min: [f32; 3], max: [f32; 3]) {
        let [lean_x, lean_y] = self.slope_inset(max[0] - min[0], max[1] - min[1], max[2] - min[2]);
        let corners = |z: f32, x: f32, y: f32| {
            [
                Vec3::new(min[0] + x, min[1] + y, z),
                Vec3::new(max[0] - x, min[1] + y, z),
                Vec3::new(max[0] - x, max[1] - y, z),
                Vec3::new(min[0] + x, max[1] - y, z),
            ]
        };
        self.cuboid(corners(min[2], 0.0, 0.0), corners(max[2], lean_x, lean_y));
    }

    /// How far in the top of a box `width` across, `depth` deep, and `height` tall is drawn, either
    /// way, for the slope its sides lean at now: never more than `SLOPE_INSET_MOST` of the box.
    fn slope_inset(&self, width: f32, depth: f32, height: f32) -> [f32; 2] {
        let lean = self.slope * height.max(0.0);
        [lean.min(width * SLOPE_INSET_MOST), lean.min(depth * SLOPE_INSET_MOST)]
    }

    /// A long box between two points, such as a gun barrel.
    fn beam(&mut self, from: [f32; 3], to: [f32; 3], half_width: f32, half_height: f32) {
        let (from, to) = (Vec3::from(from), Vec3::from(to));
        let side = (to - from).cross(Vec3::Z).normalize_or_zero() * half_width;
        let up = side.cross(to - from).normalize_or_zero() * half_height;
        let ring = |at: Vec3| [at - side - up, at + side - up, at + side + up, at - side + up];
        self.cuboid(ring(from), ring(to));
    }

    /// A solid from a flat, convex outline, from one height to another. Each end is the outline
    /// scaled about its middle, so that a hull can be narrower at the keel than at the deck.
    fn prism(&mut self, outline: &[[f32; 2]], z: [f32; 2], scale: [f32; 2]) {
        let middle = outline.iter().fold([0.0, 0.0], |sum, point| [sum[0] + point[0], sum[1] + point[1]]).map(|sum| sum / outline.len() as f32);
        let ring = |z: f32, scale: f32| outline.iter().map(|point| Vec3::new(middle[0] + (point[0] - middle[0]) * scale, middle[1] + (point[1] - middle[1]) * scale, z)).collect::<Vec<_>>();
        let (bottom, top) = (ring(z[0], scale[0]), ring(z[1], scale[1]));
        let part_center = Vec3::new(middle[0], middle[1], (z[0] + z[1]) * 0.5);
        self.face(&bottom, part_center);
        self.face(&top, part_center);
        for index in 0..outline.len() {
            let next = (index + 1) % outline.len();
            self.face(&[bottom[index], bottom[next], top[next], top[index]], part_center);
        }
    }

    /// A box whose top edges are cut back by `cut`, so that it catches the light along them.
    fn bevel(&mut self, min: [f32; 3], max: [f32; 3], cut: f32) {
        let lower = max[2] - cut;
        self.block(min, [max[0], max[1], lower]);
        // The cut starts where the box's sides end, leaning in if they do.
        let (width, depth) = (max[0] - min[0], max[1] - min[1]);
        let [lean_x, lean_y] = self.slope_inset(width, depth, lower - min[2]);
        let corners = |x: f32, y: f32, z: f32| {
            [
                Vec3::new(min[0] + x, min[1] + y, z),
                Vec3::new(max[0] - x, min[1] + y, z),
                Vec3::new(max[0] - x, max[1] - y, z),
                Vec3::new(min[0] + x, max[1] - y, z),
            ]
        };
        self.cuboid(corners(lean_x, lean_y, lower), corners((lean_x + cut).min(width * 0.45), (lean_y + cut).min(depth * 0.45), max[2]));
    }

    /// A half-round roof along Y, from the side walls at `half_width` up to `rise` above `z`.
    fn arch(&mut self, center_x: f32, half_width: f32, y: [f32; 2], z: f32, rise: f32, segments: usize) {
        let at = |index: usize, y: f32| {
            let angle = index as f32 / segments as f32 * std::f32::consts::PI;
            Vec3::new(center_x + angle.cos() * half_width, y, z + angle.sin() * rise)
        };
        let part_center = Vec3::new(center_x, (y[0] + y[1]) * 0.5, z);
        for index in 0..segments {
            self.face(&[at(index, y[0]), at(index + 1, y[0]), at(index + 1, y[1]), at(index, y[1])], part_center);
        }
        for end in y {
            self.face(&(0..=segments).map(|index| at(index, end)).collect::<Vec<_>>(), part_center);
        }
    }

    /// A ship's hull from stern to bow along Y, from one side of its outline as seen from above:
    /// `[half width, y]` from the stern to the bow, which the other side mirrors. The outline is
    /// what tells one ship from another at a distance, so each ship has its own. Narrower at the
    /// keel, with a dark band at the waterline and a raised forecastle from `forecastle` forward.
    /// The deck is at -0.2, and -0.16 on the forecastle.
    fn hull(&mut self, side: &[[f32; 2]], forecastle: f32) {
        let both_sides = |side: &[[f32; 2]]| side.iter().copied().chain(side.iter().rev().map(|&[x, y]| [-x, y])).collect::<Vec<_>>();
        let outline = both_sides(side);
        self.paint(Material::Metal);
        self.prism(&outline, [-0.5, -0.46], [0.62, 0.67]);
        self.paint(Material::Hull);
        self.prism(&outline, [-0.46, -0.2], [0.67, 1.0]);
        // The side forward of the forecastle's break, starting where it crosses the side.
        let crossing = side.windows(2).find(|pair| pair[0][1] <= forecastle && pair[1][1] > forecastle).map(|pair| {
            let along = (forecastle - pair[0][1]) / (pair[1][1] - pair[0][1]);
            [pair[0][0] + (pair[1][0] - pair[0][0]) * along, forecastle]
        });
        let fore: Vec<[f32; 2]> = crossing.into_iter().chain(side.iter().copied().filter(|point| point[1] > forecastle)).collect();
        self.prism(&both_sides(&fore), [-0.2, -0.16], [1.0, 1.0]);
        // The Garrison's hard edges: an armor belt standing proud of the side, and a deck edge
        // that overhangs it, each a sharp line of shadow from end to end (the Survey
        // Directorate's hulls round over instead, `survey_hull`).
        // Widened across only, so that neither runs past the stem or the stern. The deck edge
        // carries the team's color, a crisp line round the ship.
        let wider = |by: f32, inset: f32| outline.iter().map(|&[x, y]| [x * by, y.clamp(-0.5 + inset, 0.5 - inset)]).collect::<Vec<_>>();
        self.paint(Material::Metal);
        self.prism(&wider(0.95, 0.03), [-0.36, -0.3], [1.0, 1.0]);
        self.paint(Material::Trim);
        self.prism(&wider(1.05, 0.0), [-0.215, -0.2], [1.0, 1.0]);
    }

    /// A rounded body along Y, such as a fuselage or an engine, through cross-sections of
    /// `sides` sides, each `[y, half width, half height, height of its middle]`, centered on `x`.
    fn body(&mut self, x: f32, stations: &[[f32; 4]], sides: usize) {
        let sides = round_sides(sides, stations.iter().map(|station| station[1].max(station[2])).fold(0.0, f32::max));
        let ring = |station: [f32; 4]| {
            (0..sides)
                .map(|index| {
                    let angle = index as f32 / sides as f32 * std::f32::consts::TAU;
                    Vec3::new(x + angle.cos() * station[1], station[0], station[3] + angle.sin() * station[2])
                })
                .collect::<Vec<_>>()
        };
        for pair in stations.windows(2) {
            let (from, to) = (ring(pair[0]), ring(pair[1]));
            let middle = Vec3::new(x, (pair[0][0] + pair[1][0]) * 0.5, (pair[0][3] + pair[1][3]) * 0.5);
            // As triangles, since neighbouring cross-sections need not be the same shape.
            for index in 0..sides {
                let next = (index + 1) % sides;
                self.face(&[from[index], from[next], to[next]], middle);
                self.face(&[from[index], to[next], to[index]], middle);
            }
        }
        for station in [stations[0], stations[stations.len() - 1]] {
            let middle = Vec3::new(x, (stations[0][0] + stations[stations.len() - 1][0]) * 0.5, station[3]);
            self.face(&ring(station), middle);
        }
    }

    /// A pair of wings, from roots `root_x` either side of the middle out to tips at `tip_x`.
    /// Each chord is `[trailing edge, leading edge]` along Y, and each wing thins from its root's
    /// half thickness to its tip's, about the height `z`.
    fn wings(&mut self, root_x: f32, tip_x: f32, root_chord: [f32; 2], tip_chord: [f32; 2], half_thickness: [f32; 2], z: f32) {
        for side in [-1.0_f32, 1.0] {
            let (root, tip) = (root_x * side, tip_x * side);
            let corners = |up: f32| {
                [
                    Vec3::new(root, root_chord[0], z + up * half_thickness[0]),
                    Vec3::new(tip, tip_chord[0], z + up * half_thickness[1]),
                    Vec3::new(tip, tip_chord[1], z + up * half_thickness[1]),
                    Vec3::new(root, root_chord[1], z + up * half_thickness[0]),
                ]
            };
            self.cuboid(corners(-1.0), corners(1.0));
        }
    }

    /// The outer `share` of a pair of `wings` drawn with the same arguments, in the current
    /// material, a little thicker so that it wraps the wing under it: team-colored wingtips,
    /// which show from above.
    /// The shape's main wing (`Shape::main_wing`), and its tips in the given paint over the
    /// outer share of it, if any.
    fn main_wing(&mut self, shape: Shape, tips: Option<(Material, f32)>) {
        let Wing { root_x, tip_x, root_chord, tip_chord, half_thickness, z } = shape.main_wing().expect("a fixed-wing aircraft");
        self.wings(root_x, tip_x, root_chord, tip_chord, half_thickness, z);
        if let Some((material, share)) = tips {
            let before = self.material;
            self.paint(material);
            self.wing_tips(root_x, tip_x, root_chord, tip_chord, half_thickness, z, share);
            self.paint(before);
        }
    }

    // The same arguments as `wings`, to be called with them, and the share.
    #[allow(clippy::too_many_arguments)]
    fn wing_tips(&mut self, root_x: f32, tip_x: f32, root_chord: [f32; 2], tip_chord: [f32; 2], half_thickness: [f32; 2], z: f32, share: f32) {
        let along = 1.0 - share;
        let lerp = |from: f32, to: f32| from + (to - from) * along;
        let inner_x = lerp(root_x, tip_x);
        let inner_chord = [lerp(root_chord[0], tip_chord[0]), lerp(root_chord[1], tip_chord[1])];
        let inner_thickness = lerp(half_thickness[0], half_thickness[1]);
        let wrap = 0.003_f32;
        let inside = |value: f32| value.clamp(-0.5, 0.5);
        self.wings(
            inner_x,
            inside(tip_x + wrap.copysign(tip_x)),
            [inside(inner_chord[0] - wrap), inside(inner_chord[1] + wrap)],
            [inside(tip_chord[0] - wrap), inside(tip_chord[1] + wrap)],
            [inner_thickness + wrap, half_thickness[1] + wrap],
            z,
        );
    }

    /// An upright fin at `x`, from its root chord at height `root_z` up to its tip chord at
    /// `tip_z`, each `[trailing edge, leading edge]` along Y.
    fn fin(&mut self, x: f32, root_chord: [f32; 2], root_z: f32, tip_chord: [f32; 2], tip_z: f32, half_thickness: f32) {
        let corners = |chord: [f32; 2], z: f32| {
            [
                Vec3::new(x - half_thickness, chord[0], z),
                Vec3::new(x + half_thickness, chord[0], z),
                Vec3::new(x + half_thickness, chord[1], z),
                Vec3::new(x - half_thickness, chord[1], z),
            ]
        };
        self.cuboid(corners(root_chord, root_z), corners(tip_chord, tip_z));
    }

    /// A gun turret: a team-colored gun house with barrels pointing along +Y, or -Y if `aft`.
    /// Flat armor plates, a sloped face and chamfered front corners: the Garrison's hard edges,
    /// where the Survey Directorate's are lenses (`survey_turret`).
    fn turret(&mut self, at: [f32; 2], z: [f32; 2], radius: f32, barrels: usize, length: f32, aft: bool) {
        self.paint(Material::Trim);
        let direction = if aft { -1.0 } else { 1.0 };
        let house = [[-1.0, -0.78], [1.0, -0.78], [1.0, 0.3], [0.5, 0.9], [-0.5, 0.9], [-1.0, 0.3]].map(|[x, y]: [f32; 2]| [at[0] + x * radius, at[1] + y * radius * direction]);
        let house: Vec<[f32; 2]> = if aft { house.iter().rev().copied().collect() } else { house.to_vec() };
        self.prism(&house, z, [1.0, 0.8]);
        self.barrels(at, z, radius, barrels, length, aft);
    }

    /// A turret's barrels, out of its middle at half its height, along +Y, or -Y if `aft`.
    fn barrels(&mut self, at: [f32; 2], z: [f32; 2], radius: f32, barrels: usize, length: f32, aft: bool) {
        self.paint(Material::Metal);
        let direction = if aft { -1.0 } else { 1.0 };
        let height = (z[0] + z[1]) * 0.5;
        // Guns forward kick back and flash as they fire. Recoil runs along -Y, so guns aft keep still.
        let motion = if aft { 0 } else { motion::RECOIL };
        for index in 0..barrels {
            let x = at[0] + (index as f32 - (barrels as f32 - 1.0) * 0.5) * radius * 0.6;
            let tip = at[1] + direction * (radius + length);
            self.moving(motion, [x, at[1], height], |mesh| mesh.beam([x, at[1], height], [x, tip, height], radius * 0.14, radius * 0.14));
            if !aft {
                self.flash([x, tip, height], radius * 0.3);
            }
        }
    }

    /// The floor of a land factory's bay, ramps down from both of its open ends, east and west,
    /// and guide lights along it, lit while it builds.
    fn factory_floor(&mut self) {
        self.paint(Material::Hull);
        self.block([-0.42, -0.5, -0.5], [0.42, 0.5, -0.44]);
        for side in [-1.0_f32, 1.0] {
            let (inner, outer) = (0.42 * side, 0.5 * side);
            let (low, high) = (inner.min(outer), inner.max(outer));
            let z = |x: f32| if (x - inner).abs() < 1e-6 { -0.44 } else { -0.495 };
            self.cuboid(
                [Vec3::new(low, -0.34, -0.5), Vec3::new(high, -0.34, -0.5), Vec3::new(high, 0.34, -0.5), Vec3::new(low, 0.34, -0.5)],
                [Vec3::new(low, -0.34, z(low)), Vec3::new(high, -0.34, z(high)), Vec3::new(high, 0.34, z(high)), Vec3::new(low, 0.34, z(low))],
            );
        }
        // Guide lights along the floor, lit while it builds.
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for y in [-0.33_f32, 0.33] {
                mesh.block([-0.4, y - 0.01, -0.44], [0.4, y + 0.01, -0.43]);
            }
        });
    }

    /// The T2 bay's higher walls, with buttresses, a row of windows, and the team's stripe.
    fn bay_walls_t2(&mut self) {
        for (y, outward) in [(-0.47_f32, -1.0_f32), (0.31, 1.0)] {
            self.paint(Material::Hull);
            self.bevel([-0.46, y, -0.44], [0.46, y + 0.16, 0.0], 0.03);
            for x in [-0.3_f32, 0.0, 0.3] {
                let face = if outward < 0.0 { y } else { y + 0.16 };
                self.bevel([x - 0.04, face.min(face + 0.03 * outward), -0.44], [x + 0.04, face.max(face + 0.03 * outward), -0.08], 0.01);
            }
            self.paint(Material::Glow);
            let inner = if outward < 0.0 { y + 0.16 } else { y };
            self.block([-0.4, inner - 0.005, -0.2], [0.4, inner + 0.005, -0.14]);
            self.paint(Material::Trim);
            self.block([-0.46, y, 0.0], [0.46, y + 0.16, 0.05]);
        }
    }

    /// The T3 bay's heavy walls, with sloped armor, inside faces lit, and the team's stripe on top.
    fn bay_walls_t3(&mut self) {
        for (y, outward) in [(-0.5_f32, -1.0_f32), (0.32, 1.0)] {
            let (outer, inner) = if outward < 0.0 { (y, y + 0.18) } else { (y + 0.18, y) };
            let top_outer = outer - 0.07 * outward;
            self.paint(Material::Hull);
            let (low, high) = (outer.min(inner), outer.max(inner));
            let (top_low, top_high) = (top_outer.min(inner), top_outer.max(inner));
            self.cuboid(
                [Vec3::new(-0.47, low, -0.44), Vec3::new(0.47, low, -0.44), Vec3::new(0.47, high, -0.44), Vec3::new(-0.47, high, -0.44)],
                [Vec3::new(-0.47, top_low, 0.06), Vec3::new(0.47, top_low, 0.06), Vec3::new(0.47, top_high, 0.06), Vec3::new(-0.47, top_high, 0.06)],
            );
            self.paint(Material::Glow);
            self.block([-0.42, inner - 0.006, -0.3], [0.42, inner + 0.006, -0.25]);
            self.block([-0.42, inner - 0.006, -0.1], [0.42, inner + 0.006, -0.06]);
            self.paint(Material::Trim);
            self.block([-0.47, top_low, 0.06], [0.47, top_high, 0.1]);
            // And a band across the sloped armor outside.
            let face = |z: f32| outer + (top_outer - outer) * ((z + 0.44) / 0.5);
            let ring = |z: f32| {
                let (inside, outside) = (face(z) - 0.002 * outward, face(z) + 0.012 * outward);
                [Vec3::new(-0.47, inside, z), Vec3::new(0.47, inside, z), Vec3::new(0.47, outside, z), Vec3::new(-0.47, outside, z)]
            };
            self.cuboid(ring(-0.24), ring(-0.12));
        }
    }

    /// An air factory's deck, with a round pad in the middle for what it builds, ringed with
    /// lights, and lines painted across it.
    fn air_deck(&mut self) {
        self.paint(Material::Hull);
        self.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.44], 0.02);
        self.paint(Material::Metal);
        self.frustum([0.0, 0.0], [-0.44, -0.43], [0.31, 0.31], 20);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for step in 0..10 {
                let angle = step as f32 / 10.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos() * 0.33, angle.sin() * 0.33);
                mesh.block([x - 0.015, y - 0.015, -0.44], [x + 0.015, y + 0.015, -0.42]);
            }
        });
        // Painted lines across the pad.
        self.paint(Material::Trim);
        self.block([-0.22, -0.02, -0.43], [0.22, 0.02, -0.425]);
    }

    /// A dock's piers down the long sides, north and south, with open water between them: a slip
    /// open at both ends, east and west, where ships are built afloat and sail out. With the
    /// team's stripe, bollards, and buoy lights at the open ends.
    fn piers(&mut self) {
        self.paint(Material::Hull);
        for y in [-0.5_f32, 0.32] {
            self.bevel([-0.5, y, -0.5], [0.5, y + 0.18, -0.32], 0.03);
        }
        // The team's stripe along each pier's outer edge.
        self.paint(Material::Trim);
        for y in [-0.49_f32, 0.43] {
            self.block([-0.47, y, -0.33], [0.47, y + 0.06, -0.31]);
        }
        // Bollards along the piers' inner edges.
        self.paint(Material::Metal);
        for y in [-0.33_f32, 0.33] {
            for x in [-0.4_f32, -0.2, 0.0, 0.2, 0.4] {
                self.frustum([x, y], [-0.32, -0.28], [0.015, 0.015], 6);
            }
        }
        // Buoy lights at the open ends.
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for x in [-0.48_f32, 0.48] {
                for y in [-0.3_f32, 0.3] {
                    mesh.block([x - 0.02, y - 0.02, -0.34], [x + 0.02, y + 0.02, -0.3]);
                }
            }
        });
    }

    /// Lights along the faces of a T3 dock's seawalls.
    fn lit_seawalls(&mut self) {
        self.paint(Material::Glow);
        for y in [-0.325_f32, 0.325] {
            self.block([-0.48, y - 0.006, -0.38], [0.48, y + 0.006, -0.34]);
        }
    }

    /// A support factory's service arm: a team-colored housing standing on `foot`, and a jointed
    /// boom reaching `reach` out from it, across and along, with a tool at its end that glows
    /// while it builds. Support factories are built with booms slanting over the bay in place of
    /// their headquarters' straight gantries, cranes, and towers, since from the camera's height
    /// how parts lie across the ground shows far more than how high they stand.
    fn service_arm(&mut self, foot: [f32; 3], reach: [f32; 2]) {
        let [x, y, z] = foot;
        self.paint(Material::Trim);
        self.bevel([x - 0.075, y - 0.075, z], [x + 0.075, y + 0.075, z + 0.08], 0.02);
        let shoulder = [x, y, z + 0.07];
        let elbow = [x + reach[0] * 0.4, y + reach[1] * 0.4, z + 0.22];
        let wrist = [x + reach[0], y + reach[1], z + 0.12];
        self.paint(Material::Metal);
        self.beam(shoulder, elbow, 0.045, 0.04);
        self.beam(elbow, wrist, 0.038, 0.032);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([wrist[0] - 0.035, wrist[1] - 0.035, wrist[2] - 0.08], [wrist[0] + 0.035, wrist[1] + 0.035, wrist[2]]));
    }

    /// A low team-colored service block across an air deck, between the two `y`, on a plinth, for
    /// service arms to stand on.
    fn service_block(&mut self, y: [f32; 2]) {
        self.paint(Material::Hull);
        self.block([-0.45, y[0], -0.44], [0.45, y[1], -0.41]);
        self.paint(Material::Trim);
        self.bevel([-0.44, y[0], -0.41], [0.44, y[1], -0.27], 0.02);
    }

    /// A shed along an air deck's west (`side` -1) or east (1) edge, between the two `y`, under
    /// a team-colored roof. A headquarters air factory gains one with each tier, so that from
    /// above its hangars grow from a bar along one edge to an L and then a U around the pad.
    fn deck_wing(&mut self, side: f32, y: [f32; 2], height: f32) {
        let (west, east) = if side < 0.0 { (-0.5, -0.36) } else { (0.36, 0.5) };
        let top = -0.44 + height;
        self.paint(Material::Hull);
        self.bevel([west, y[0], -0.44], [east, y[1], top], 0.03);
        self.paint(Material::Trim);
        self.block([west + 0.02, y[0] + 0.02, top], [east - 0.02, y[1] - 0.02, top + 0.015]);
        // A lit door towards the pad.
        self.paint(Material::Glow);
        let door = if side < 0.0 { east } else { west };
        self.block([door - 0.006, y[0] + 0.1, -0.42], [door + 0.006, y[1] - 0.1, -0.44 + height * 0.55]);
    }

    /// A low team-colored service wall along an air deck's west (`side` -1) or east (1) edge, on
    /// a plinth, for service arms to stand on. Support air factories have these where their
    /// headquarters have hangars and towers.
    fn service_wall(&mut self, side: f32) {
        let (west, east) = if side < 0.0 { (-0.5, -0.34) } else { (0.34, 0.5) };
        self.paint(Material::Hull);
        self.block([west, -0.46, -0.44], [east, 0.46, -0.41]);
        self.paint(Material::Trim);
        self.bevel([west + 0.01, -0.45, -0.41], [east - 0.01, 0.45, -0.27], 0.02);
    }

    /// A roof over one end of a dock's slip, the west (`side` -1) or east (1), `depth` along it,
    /// from pier to pier on posts, with the team's bands across it. A headquarters naval factory
    /// gains one with each tier past the first: ships are finished under cover and sail out
    /// through the open end.
    fn slip_roof(&mut self, side: f32, depth: f32, top: f32) {
        let (west, east) = if side < 0.0 { (-0.5, -0.5 + depth) } else { (0.5 - depth, 0.5) };
        self.paint(Material::Metal);
        for x in [west + 0.03, east - 0.03] {
            for y in [-0.4_f32, 0.4] {
                self.block([x - 0.025, y - 0.025, -0.32], [x + 0.025, y + 0.025, top - 0.05]);
            }
        }
        self.paint(Material::Hull);
        self.bevel([west, -0.46, top - 0.06], [east, 0.46, top], 0.03);
        self.paint(Material::Trim);
        for y in [-0.34_f32, 0.2] {
            self.block([west + 0.03, y, top], [east - 0.03, y + 0.14, top + 0.012]);
        }
    }

    /// A team-colored service deck along a dock's pier, its southern edge at `y`: the inner half
    /// of the pier's top, beside the stripe along its outer edge.
    fn service_deck(&mut self, y: f32) {
        self.paint(Material::Trim);
        self.block([-0.47, y, -0.32], [0.47, y + 0.08, -0.3]);
    }

    /// A finger pier out into a dock's slip at `x`, from the south pier (`side` -1) or the north
    /// (1), with a service arm at its end reaching `reach`. Support naval factories have these
    /// where their headquarters have cranes and roofs: teeth along the slip, seen from above.
    fn finger_pier(&mut self, x: f32, side: f32, reach: [f32; 2]) {
        let (south, north) = if side < 0.0 { (-0.34, -0.15) } else { (0.15, 0.34) };
        self.paint(Material::Hull);
        self.bevel([x - 0.075, south, -0.5], [x + 0.075, north, -0.34], 0.02);
        self.paint(Material::Trim);
        self.block([x - 0.05, south + 0.02, -0.34], [x + 0.05, north - 0.02, -0.328]);
        self.service_arm([x, side * 0.21, -0.34], reach);
    }

    /// A torpedo launcher's turret, low on the water: a wide team-colored drum of `radius`, and a
    /// pod of two tubes under a hood at each of `pods` across it.
    fn torpedo_turret(&mut self, radius: f32, tube: f32, pods: &[f32]) {
        self.paint(Material::Trim);
        self.frustum([0.0, -0.04], [-0.05, 0.06], [radius, radius * 0.88], 10);
        for &x in pods {
            self.torpedo_pod(x, tube);
        }
    }

    /// Two torpedo tubes side by side about `x`, which kick back as they fire, their mouths lit,
    /// under an armored hood.
    fn torpedo_pod(&mut self, x: f32, tube: f32) {
        let z = 0.04;
        for side in [-1.0_f32, 1.0] {
            let at = x + side * tube * 1.15;
            self.paint(Material::Metal);
            self.moving(motion::RECOIL, [at, 0.0, z], |mesh| mesh.body(at, &[[-0.14, tube, tube, z], [0.46, tube, tube, z]], 8));
            self.paint(Material::Glow);
            self.block([at - tube * 0.6, 0.46, z - tube * 0.6], [at + tube * 0.6, 0.47, z + tube * 0.6]);
        }
        let half = tube * 2.15 + 0.02;
        self.paint(Material::Hull);
        self.bevel([x - half, -0.24, z + tube], [x + half, 0.16, z + tube + 0.07], 0.02);
    }

    /// An engineer's turntable in team colors, carrying `arms` jointed arms side by side, braced
    /// together at the elbow and the wrist so that they move as one, each with a tool at its end
    /// that glows at work. An engineer's tech level is the number of its arms.
    fn engineer_arms(&mut self, arms: usize) {
        let spacing = ENGINEER_ARM_SPACING;
        let xs: Vec<f32> = (0..arms).map(|index| (index as f32 - (arms as f32 - 1.0) * 0.5) * spacing).collect();
        let half = xs.last().copied().unwrap_or(0.0);
        let [shoulder_y, shoulder_z] = ENGINEER_SHOULDER;
        let [elbow_y, elbow_z] = ENGINEER_ELBOW;
        let [tip_y, tip_z] = ENGINEER_TOOL_TIP;
        self.paint(Material::Trim);
        self.frustum([0.0, -0.12], [-0.12, 0.02], [0.24 + half * 0.4, 0.2 + half * 0.4], 8);
        self.paint(Material::Metal);
        self.frustum([0.0, -0.12], [0.02, 0.1], [0.08 + half * 0.8, 0.07 + half * 0.8], 6);
        // Each arm folds at the shoulder and the elbow: stowed back over the hull while it drives,
        // and reached out in front while it works.
        for &x in &xs {
            let elbow = [x, elbow_y, elbow_z];
            self.moving(motion::ARM, [x, shoulder_y, shoulder_z], |mesh| {
                mesh.paint(Material::Hull);
                mesh.beam([x, shoulder_y, shoulder_z], elbow, 0.05, 0.05);
            });
            self.moving(motion::FOREARM, elbow, |mesh| {
                mesh.paint(Material::Hull);
                mesh.beam(elbow, [x, tip_y - 0.02, 0.3], 0.042, 0.04);
                mesh.paint(Material::Metal);
                mesh.frustum([x, tip_y], [0.3, 0.36], [0.045, 0.045], 6);
            });
            self.paint(Material::Glow);
            self.moving(motion::PULSE | motion::FOREARM, elbow, |mesh| mesh.frustum([x, tip_y], [tip_z, 0.3], [0.026, 0.056], 6));
        }
        self.paint(Material::Metal);
        self.moving(motion::ARM, [0.0, shoulder_y, shoulder_z], |mesh| mesh.block([-half - 0.05, 0.08, 0.3], [half + 0.05, 0.16, 0.42]));
        if arms > 1 {
            self.moving(motion::FOREARM, [0.0, elbow_y, elbow_z], |mesh| mesh.block([-half - 0.03, 0.33, 0.27], [half + 0.03, 0.39, 0.33]));
        }
    }

    /// A transport's ducted rotor at `at`, of `radius`: a duct, a team-colored ring over it if
    /// `ring`, and two blades crossing inside, which turn.
    fn ducted_rotor(&mut self, at: [f32; 2], radius: f32, ring: bool) {
        let [x, y] = at;
        self.paint(Material::Metal);
        self.frustum(at, [0.0, 0.1], [radius, radius], 12);
        if ring {
            self.paint(Material::Panel);
            self.frustum(at, [0.1, 0.104], [radius * 0.83, radius * 0.83], 12);
        }
        self.paint(Material::Trim);
        let blade = radius * 0.8;
        self.moving(motion::SPIN, [x, y, 0.0], |mesh| {
            mesh.block([x - blade, y - 0.018, 0.104], [x + blade, y + 0.018, 0.118]);
            mesh.block([x - 0.018, y - blade, 0.104], [x + 0.018, y + blade, 0.118]);
        });
    }

    /// A SAM launcher's turntable and its raised rack of four missiles, side by side, standing
    /// with the middle of its foot at `foot`, at `scale` of the launcher's own. The SAM Launcher
    /// is one of these on its outriggers, and a ship with the same missiles carries the same rack.
    fn sam_rack(&mut self, foot: [f32; 3], scale: f32) {
        let at = |x: f32, y: f32, z: f32| [foot[0] + x * scale, foot[1] + y * scale, foot[2] + (z + 0.1) * scale];
        let point = |x: f32, y: f32, z: f32| Vec3::from(at(x, y, z));
        self.paint(Material::Trim);
        self.bevel(at(-0.2, -0.26, -0.1), at(0.2, 0.08, 0.1), 0.03 * scale);
        self.cuboid(
            [point(-0.36, -0.24, 0.04), point(0.36, -0.24, 0.04), point(0.36, -0.16, 0.0), point(-0.36, -0.16, 0.0)],
            [point(-0.36, 0.2, 0.36), point(0.36, 0.2, 0.36), point(0.36, 0.28, 0.32), point(-0.36, 0.28, 0.32)],
        );
        for x in [-0.27_f32, -0.09, 0.09, 0.27] {
            let station = |y: f32, half: f32, z: f32| [foot[1] + y * scale, half * scale, half * scale, foot[2] + (z + 0.1) * scale];
            self.paint(Material::Hull);
            self.body(foot[0] + x * scale, &[station(-0.26, 0.05, 0.11), station(0.2, 0.05, 0.41)], 6);
            self.paint(Material::Glow);
            self.body(
                foot[0] + x * scale,
                &[station(0.2, 0.05, 0.41), station(0.3, 0.0, 0.475)],
                6,
            );
            self.launcher_mouth(at(x, 0.3, 0.475), 0.05 * scale);
        }
    }

    /// A small gun turret on an aircraft's back, standing on `foot`: a drum `size` across, painted
    /// `drum` to stand out from what it stands on, and two short barrels raised from it, forward
    /// or `aft`, which kick and flash as they fire. An aircraft's guns against other aircraft are
    /// one of these.
    fn dorsal_turret(&mut self, foot: [f32; 3], size: f32, aft: bool, drum: Material) {
        let [x, y, z] = foot;
        let way = if aft { -1.0 } else { 1.0 };
        self.paint(drum);
        self.frustum([x, y], [z, z + size * 0.9], [size, size * 0.8], 6);
        self.paint(Material::Metal);
        for side in [-0.4_f32, 0.4] {
            let from = [x + side * size, y + way * size * 0.3, z + size * 0.6];
            let to = [x + side * size, y + way * size * 2.3, z + size * 1.5];
            self.moving(motion::RECOIL, from, |mesh| {
                mesh.beam(from, to, size * 0.16, size * 0.16)
            });
            // Guns facing aft, as the strategic bomber's tail guns, are only for show.
            if !aft {
                self.flash(to, size * 0.3);
            }
        }
    }

    /// The tactical missile defense's mount, standing on `foot`, its dome `width` across: a collar,
    /// a column, and a white dome over a team-colored band, with a short gun out of its face. The
    /// same on everything that carries one, the land structure and each ship, so that it is known
    /// wherever it is seen: callers on hulls drawn at different sizes pass a `width` that comes
    /// to the same size in the world (`MISSILE_DEFENSE_WIDTH`).
    fn missile_defense_mount(&mut self, foot: [f32; 3], width: f32) {
        let [x, y, z] = foot;
        let at = |height: f32| z + height * width;
        self.paint(Material::Hull);
        self.frustum([x, y], [z, at(0.25)], [0.42 * width, 0.34 * width], 6);
        self.paint(Material::Metal);
        self.frustum([x, y], [at(0.25), at(0.7)], [0.22 * width, 0.2 * width], 6);
        self.paint(Material::Trim);
        self.frustum([x, y], [at(0.7), at(0.85)], [0.5 * width, 0.5 * width], 8);
        self.paint(Material::Hull);
        self.frustum([x, y], [at(0.85), at(1.3)], [0.5 * width, 0.42 * width], 8);
        self.frustum([x, y], [at(1.3), at(1.55)], [0.42 * width, 0.16 * width], 8);
        self.paint(Material::Metal);
        self.beam([x, y + 0.3 * width, at(1.05)], [x, y + 0.85 * width, at(1.05)], 0.07 * width, 0.07 * width);
    }

    /// The T1 anti-air gun, standing with the middle of its foot at `foot`, drawn at `scale` of
    /// the turret's own: a slim breech between two trunnion plates, with a long barrel outside
    /// each, raised to the sky. An H from above, where a point defense is a block with its gun
    /// down the middle. The anti-air turret is one of these on its mount, and ships that carry
    /// the same gun carry the same shape.
    fn anti_air_gun(&mut self, foot: [f32; 3], scale: f32) {
        let at = |x: f32, y: f32, z: f32| [foot[0] + x * scale, foot[1] + y * scale, foot[2] + (z + 0.1) * scale];
        self.paint(Material::Trim);
        self.bevel(at(-0.1, -0.24, -0.1), at(0.1, 0.12, 0.16), 0.03 * scale);
        for x in [-0.2_f32, 0.2] {
            self.paint(Material::Trim);
            self.bevel(at(x - 0.045, -0.16, -0.1), at(x + 0.045, 0.08, 0.22), 0.02 * scale);
            self.paint(Material::Metal);
            self.moving(motion::RECOIL, at(x, -0.12, 0.08), |mesh| mesh.beam(at(x, -0.2, 0.02), at(x, 0.4, 0.44), 0.035 * scale, 0.035 * scale));
            self.flash(at(x, 0.41, 0.45), 0.045 * scale);
        }
        self.paint(Material::Hull);
        self.block(at(-0.2, -0.1, 0.02), at(0.2, -0.02, 0.08));
    }

    /// A point defense's mount: a broad skirt, a team-colored ring, and a pedestal for the gun.
    fn defense_ring(&mut self) {
        self.paint(Material::Hull);
        self.frustum([0.0, 0.0], [-0.5, -0.32], [0.48, 0.44], 8);
        self.paint(Material::Trim);
        self.frustum([0.0, 0.0], [-0.32, -0.25], [0.42, 0.4], 8);
        self.paint(Material::Hull);
        self.frustum([0.0, 0.0], [-0.25, -0.05], [0.3, 0.24], 8);
    }

    /// A round-ish solid from one radius to another. A top radius of zero makes a cone.
    /// A Survey Directorate hull: gunmetal skirts down to the ground hiding its tracks, a sealed
    /// ceramic slab `half` either side and from `y[0]` to `y[1]` along, its corners rounded to
    /// `corner`, from `z[0]` to `z[1]`, and one band of the team's color round its waist.
    fn survey_skirted_slab(&mut self, half: f32, y: [f32; 2], corner: f32, z: [f32; 2]) {
        // Never seen to touch the ground: a soft ring of light under the skirt, which hides
        // the tracks or wheels, and the body rounding over above it like a pebble.
        let corner = corner.max(half.min((y[1] - y[0]) * 0.5) * 0.75);
        let skirt = z[0] + (z[1] - z[0]) * 0.3;
        let band = z[0] + (z[1] - z[0]) * 0.55;
        self.paint(Material::Metal);
        self.motion = motion::TREAD;
        for side in [-1.0_f32, 1.0] {
            self.block([side * half * 0.6 - half * 0.18, y[0] + 0.06, -0.5], [side * half * 0.6 + half * 0.18, y[1] - 0.08, z[0] + 0.02]);
        }
        self.motion = 0;
        let outline = rounded_outline(half, y, corner);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, z[0]], [0.86, 0.9]);
        self.paint(Material::Metal);
        self.prism(&outline, [z[0], skirt], [0.9, 1.0]);
        self.paint(Material::Hull);
        let inset = rounded_outline(half - 0.01, [y[0] + 0.01, y[1] - 0.01], corner);
        self.prism(&inset, [skirt, band], [1.0, 1.0]);
        self.paint(Material::Trim);
        self.prism(&rounded_outline(half - 0.005, [y[0] + 0.005, y[1] - 0.005], corner), [band, band + 0.025], [1.0, 1.0]);
        self.paint(Material::Hull);
        let rise = z[1] - band - 0.025;
        for pair in [[0.0_f32, 1.0_f32], [0.6, 0.95], [1.0, 0.8]].windows(2) {
            self.prism(&inset, [band + 0.025 + rise * pair[0][0], band + 0.025 + rise * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
    }

    /// A Survey Directorate gun from `at` forward to `tip` along Y: a thin gunmetal barrel in a
    /// shroud, ringed with collars at `collars` along Y, its muzzle capped in ceramic, kicking
    /// back as it fires.
    fn survey_gun(&mut self, at: [f32; 3], tip: f32, radius: f32, collars: &[f32]) {
        let [x, y, z] = at;
        self.paint(Material::Metal);
        self.moving(motion::RECOIL, at, |mesh| {
            mesh.body(x, &[[y, radius * 1.25, radius * 1.25, z], [tip - 0.06, radius, radius, z]], 8);
            for &along in collars {
                mesh.body(x, &[[along, radius * 1.6, radius * 1.6, z], [along + 0.025, radius * 1.6, radius * 1.6, z]], 8);
            }
            mesh.paint(Material::Hull);
            mesh.body(x, &[[tip - 0.07, radius * 1.45, radius * 1.45, z], [tip, radius * 1.45, radius * 1.45, z]], 8);
        });
        self.flash([x, tip - 0.03, z], radius * 1.8);
    }

    /// A Survey Directorate walker's legs, `hip` either side: straight ceramic pillars `thick`
    /// through, a gunmetal knee shield on each, and flat gunmetal feet `foot` across, swinging
    /// as it walks. `lean` sets how far forward the knee and ankle stand.
    fn survey_pillar_legs(&mut self, hip: f32, thick: f32, lean: [f32; 2], foot: f32) {
        // Three legs, where the Garrison's walkers have two: one either side forward, and one
        // behind on the middle, which strides with the left. A round gunmetal hub joins them.
        self.paint(Material::Metal);
        self.lens([0.0, -0.03], -0.1, [hip * 0.8, 0.14], 0.08);
        for [x, y] in [[-hip, 0.07], [hip, 0.07], [0.0, -0.17]] {
            let (top, knee, ankle) = ([x, y, -0.05], [x * 1.08, y + lean[0], -0.26], [x * 1.12, y + lean[1], -0.44]);
            self.moving(motion::SWING, top, |mesh| {
                mesh.paint(Material::Hull);
                mesh.beam(top, knee, thick, thick);
                mesh.beam(knee, ankle, thick * 0.8, thick * 0.8);
                mesh.paint(Material::Metal);
                mesh.frustum([knee[0], knee[1]], [-0.29, -0.23], [thick * 1.15, thick * 1.15], 10);
                mesh.frustum([ankle[0], ankle[1]], [-0.5, -0.44], [foot, foot * 0.8], 12);
            });
        }
    }

    /// A Survey Directorate ship's hull along `side` (`[half width, y]` from the stern to the
    /// bow, mirrored, as `hull` takes it; `survey_side` makes one), sealed in ceramic: its sides
    /// round over from a narrow keel into the deck with no hard line anywhere, and one band of
    /// the team's color along the deck edge. The deck is at -0.2, and -0.16 forward of
    /// `forecastle`, as on a shared hull, where the turrets stand.
    fn survey_hull(&mut self, side: &[[f32; 2]], forecastle: f32) {
        let both_sides = |side: &[[f32; 2]]| side.iter().copied().chain(side.iter().rev().map(|&[x, y]| [-x, y])).collect::<Vec<_>>();
        let outline = both_sides(side);
        self.paint(Material::Metal);
        self.prism(&outline, [-0.5, -0.46], [0.5, 0.6]);
        self.paint(Material::Hull);
        for pair in [[-0.46_f32, 0.6_f32], [-0.32, 0.92], [-0.22, 1.0], [-0.2, 0.95]].windows(2) {
            self.prism(&outline, [pair[0][0], pair[1][0]], [pair[0][1], pair[1][1]]);
        }
        let crossing = side.windows(2).find(|pair| pair[0][1] <= forecastle && pair[1][1] > forecastle).map(|pair| {
            let along = (forecastle - pair[0][1]) / (pair[1][1] - pair[0][1]);
            [pair[0][0] + (pair[1][0] - pair[0][0]) * along, forecastle]
        });
        let fore: Vec<[f32; 2]> = crossing.into_iter().chain(side.iter().copied().filter(|point| point[1] > forecastle)).collect();
        if fore.len() > 1 {
            self.prism(&both_sides(&fore), [-0.2, -0.16], [0.95, 0.9]);
        }
        self.paint(Material::Trim);
        self.prism(&outline, [-0.26, -0.235], [0.985, 1.0]);
    }

    /// A Survey Directorate outrigger: a slim sealed float `half` wide either side of `x`, from
    /// `y[0]` to `y[1]`, rounded at both ends and along its sides, its top at `top`.
    fn survey_float(&mut self, x: f32, y: [f32; 2], half: f32, top: f32) {
        let outline: Vec<[f32; 2]> = (0..12)
            .map(|index| {
                let (end, step) = (index / 6, index % 6);
                let angle = std::f32::consts::PI * (step as f32 / 5.0 + end as f32);
                let middle = if end == 0 { y[1] - half } else { y[0] + half };
                [x + half * angle.cos(), middle + half * angle.sin()]
            })
            .collect();
        let keel = -0.44;
        self.paint(Material::Metal);
        self.prism(&outline, [keel, keel + 0.03], [0.45, 0.6]);
        self.paint(Material::Hull);
        let rise = top - keel - 0.03;
        for pair in [[0.0_f32, 0.6_f32], [0.55, 0.97], [1.0, 0.8]].windows(2) {
            self.prism(&outline, [keel + 0.03 + rise * pair[0][0], keel + 0.03 + rise * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
    }

    /// A Survey Directorate wing deck joining a ship's hulls: a sealed slab `half` either side
    /// of the middle from `y[0]` to `y[1]`, rounded at its corners, its top at `top`, with a
    /// strip of light along its aft edge between the hulls, where the drives glow.
    fn survey_wing_deck(&mut self, half: f32, y: [f32; 2], top: f32) {
        self.paint(Material::Hull);
        let outline = rounded_outline(half, y, (y[1] - y[0]).min(half) * 0.35);
        self.prism(&outline, [top - 0.07, top], [0.94, 1.0]);
        self.paint(Material::Glow);
        self.block([-half * 0.85, y[0] - 0.006, top - 0.07], [half * 0.85, y[0] + 0.01, top - 0.045]);
    }

    /// A Survey Directorate gun turret: a low team-colored lens, its barrels out of its face at
    /// half its height as a shared turret's are (`barrels`), with a ceramic crown and a
    /// black-glass sight. Round where the Garrison's are flat-plated gun houses.
    fn survey_turret(&mut self, z: [f32; 2], radius: f32, barrels: usize, length: f32) {
        self.paint(Material::Hull);
        self.lens([0.0, -radius * 0.05], z[0], [radius, radius * 1.05], z[1] - z[0]);
        self.paint(Material::Trim);
        self.frustum([0.0, -radius * 0.05], [z[0] + (z[1] - z[0]) * 0.18, z[0] + (z[1] - z[0]) * 0.34], [radius * 1.004, radius * 0.99], 16);
        self.paint(Material::Glass);
        self.lens([0.0, radius * 0.35], z[0] + (z[1] - z[0]) * 0.72, [radius * 0.35, radius * 0.22], (z[1] - z[0]) * 0.3);
        self.barrels([0.0, 0.0], z, radius, barrels, length, false);
    }

    /// A Survey Directorate ship's array mast at `y` from `foot` up to `top`: a thin gunmetal
    /// mast with a black-glass array panel facing ahead and a gold bead at its head.
    fn survey_mast(&mut self, y: f32, foot: f32, top: f32, width: f32) {
        self.paint(Material::Metal);
        self.frustum([0.0, y], [foot, top], [0.014, 0.009], 6);
        self.paint(Material::Glass);
        let panel = foot + (top - foot) * 0.55;
        self.block([-width, y - 0.012, panel], [width, y + 0.012, panel + width * 1.2]);
        self.paint(Material::Panel);
        self.ball([0.0, y, top], 0.018, 6, 3);
    }

    /// A Survey Directorate aircraft: a blended body through `body` and a wing from `wing`'s
    /// root to its tip (`[root x, tip x]`, chords and half thicknesses as `wings` takes them),
    /// with no tail, one band of the team's color along the wing's trailing edge, a gold visor
    /// through `visor`, and a glowing engine slot at the tail of the body.
    #[allow(clippy::too_many_arguments)]
    fn survey_wing_body(&mut self, body: &[[f32; 4]], span: [f32; 2], root_chord: [f32; 2], tip_chord: [f32; 2], thick: [f32; 2], z: f32, visor: &[[f32; 4]]) {
        self.paint(Material::Hull);
        self.body(0.0, body, 8);
        self.wings(span[0], span[1], root_chord, tip_chord, thick, z);
        self.paint(Material::Trim);
        let band = |chord: [f32; 2]| [chord[0] + 0.02, chord[0] + 0.045];
        self.wings(span[0] + 0.02, span[1] - 0.01, band(root_chord), band(tip_chord), [thick[0] * 1.15, thick[1] * 1.15], z);
        self.paint(Material::Panel);
        self.body(0.0, visor, 6);
        let tail = body[0];
        self.paint(Material::Glow);
        self.block([-tail[1] * 0.8, tail[0], tail[3] - tail[2] * 0.5], [tail[1] * 0.8, tail[0] + 0.02, tail[3] + tail[2] * 0.5]);
    }

    /// A Survey Directorate lens: a low dome over an ellipse `radius` across and along about
    /// `center`, from `z` up `height`, its sides rounding over into a small flat crown. Turrets
    /// and bodies are lenses, flowing out of what they stand on, where the Garrison's are drums
    /// and boxes.
    fn lens(&mut self, center: [f32; 2], z: f32, radius: [f32; 2], height: f32) {
        let outline = ellipse(center, radius, 20);
        for pair in [[0.0_f32, 1.0_f32], [0.4, 0.94], [0.72, 0.76], [1.0, 0.36]].windows(2) {
            self.prism(&outline, [z + height * pair[0][0], z + height * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
    }

    /// A Survey Directorate pod: a lens on its back under a lens, an egg flattened top and
    /// bottom, for walkers' bodies, from `z[0]` to `z[1]`.
    fn pod(&mut self, center: [f32; 2], z: [f32; 2], radius: [f32; 2]) {
        let outline = ellipse(center, radius, 20);
        let middle = z[0] + (z[1] - z[0]) * 0.4;
        let below = middle - z[0];
        for pair in [[1.0_f32, 0.4_f32], [0.55, 0.85], [0.0, 1.0]].windows(2) {
            self.prism(&outline, [middle - below * pair[0][0], middle - below * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
        self.lens(center, middle, radius, z[1] - middle);
    }

    /// A Survey Directorate ship's superstructure: one teardrop, round aft and drawn to a point
    /// forward, `half` either side, from `y[0]` to `y[1]`, rising from the deck to `top` and
    /// rounding over, with a black-glass bridge band across its front and gold foil along it.
    fn survey_teardrop(&mut self, half: f32, y: [f32; 2], top: f32) {
        let outline = teardrop(half, y);
        let rise = top + 0.2;
        self.paint(Material::Hull);
        for pair in [[0.0_f32, 1.0_f32], [0.6, 0.86], [1.0, 0.4]].windows(2) {
            self.prism(&outline, [-0.2 + rise * pair[0][0], -0.2 + rise * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
        self.paint(Material::Glass);
        self.prism(&outline, [-0.2 + rise * 0.5, -0.2 + rise * 0.6], [0.93, 0.915]);
        self.paint(Material::Panel);
        self.prism(&outline, [-0.2 + rise * 0.2, -0.2 + rise * 0.25], [1.004, 1.0]);
    }

    /// A Survey Directorate rotor duct: a flat ceramic ring `radius` about `center` from `z[0]`
    /// to `z[1]`, with a lip of light inside it, so that its rotorcraft read as ring craft.
    fn duct_ring(&mut self, center: [f32; 2], z: [f32; 2], radius: f32) {
        const SEGMENTS: usize = 12;
        let at = |index: usize, reach: f32, height: f32| {
            let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + angle.cos() * reach, center[1] + angle.sin() * reach, height)
        };
        for (material, inner, outer) in [(Material::Hull, 0.88, 1.0), (Material::Glow, 0.85, 0.88)] {
            self.paint(material);
            for index in 0..SEGMENTS {
                let next = (index + 1) % SEGMENTS;
                let ring = |height: f32| [at(index, radius * inner, height), at(next, radius * inner, height), at(next, radius * outer, height), at(index, radius * outer, height)];
                self.cuboid(ring(z[0]), ring(z[1]));
            }
        }
    }

    /// A Survey Directorate factory's floor: a sealed ceramic disc `radius` across and along,
    /// floating over a ring of light, never seen to touch the ground, its top at `top`, with the
    /// team's band round its rim, a black-glass bay ringed in gold foil, and guide lights round
    /// the bay, lit while it builds.
    fn survey_plinth(&mut self, radius: [f32; 2], top: f32) {
        let outline = ellipse([0.0, 0.0], radius, 20);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, -0.475], [0.86, 0.94]);
        self.paint(Material::Hull);
        self.prism(&outline, [-0.475, top - 0.012], [0.96, 1.0]);
        self.prism(&outline, [top - 0.012, top], [1.0, 0.975]);
        self.paint(Material::Trim);
        self.prism(&outline, [top - 0.04, top - 0.016], [1.006, 1.006]);
        self.paint(Material::Panel);
        self.prism(&ellipse([0.0, 0.0], [radius[0] * 0.7, radius[1] * 0.7], 20), [top, top + 0.003], [1.0, 1.0]);
        self.paint(Material::Glass);
        self.prism(&ellipse([0.0, 0.0], [radius[0] * 0.64, radius[1] * 0.64], 20), [top + 0.003, top + 0.006], [1.0, 1.0]);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for step in 0..6 {
                let angle = (step as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos() * radius[0] * 0.67, angle.sin() * radius[1] * 0.67);
                mesh.block([x - 0.012, y - 0.012, top + 0.003], [x + 0.012, y + 0.012, top + 0.012]);
            }
        });
    }

    /// A Survey Directorate ring gate: a ceramic arch standing across the bay at `x`, from the
    /// floor at `z` either side `half` out to `rise` above it, `thick` through along X, with a
    /// lip of light round its inside and a black-glass array at its crown. What the factory
    /// makes takes shape inside its rings, which are what tells its factories from the
    /// Garrison's sheds and cranes from any distance.
    fn survey_gate(&mut self, x: f32, half: f32, z: f32, rise: f32, thick: f32) {
        const SEGMENTS: usize = 8;
        let band = half * 0.13;
        let at = |index: usize, inset: f32, along: f32| {
            let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::PI;
            Vec3::new(along, angle.cos() * (half - inset), z + angle.sin() * (rise - inset))
        };
        for (material, from, to) in [(Material::Hull, 0.0, band * 0.75), (Material::Glow, band * 0.75, band)] {
            self.paint(material);
            let width = if material == Material::Glow { thick * 0.6 } else { thick };
            for index in 0..SEGMENTS {
                let side = |along: f32| [at(index, to, along), at(index + 1, to, along), at(index + 1, from, along), at(index, from, along)];
                self.cuboid(side(x - width * 0.5), side(x + width * 0.5));
            }
        }
        // Feet that flow down into the floor, and the array at its crown.
        self.paint(Material::Hull);
        for side in [-1.0_f32, 1.0] {
            let y = side * (half - band * 0.4);
            self.frustum([x, y], [z - 0.02, z + 0.05], [band * 0.95, band * 0.5], 6);
        }
        self.paint(Material::Glass);
        self.block([x - thick * 0.55, -band * 1.6, z + rise - band * 0.2], [x + thick * 0.55, band * 1.6, z + rise + 0.012]);
        self.paint(Material::Trim);
        self.block([x - thick * 0.45, -band * 1.2, z + rise + 0.012], [x + thick * 0.45, band * 1.2, z + rise + 0.03]);
    }

    /// A Survey Directorate lift ring: a flat ring of ceramic `radius` about the middle,
    /// floating at `z`, its inside lit, held up on three slender curved pylons from the floor
    /// at `floor`, over which an aircraft is made and lifts away.
    fn survey_lift_ring(&mut self, radius: f32, z: f32, floor: f32, pylons: bool) {
        const SEGMENTS: usize = 10;
        let at = |index: usize, reach: f32, height: f32| {
            let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            Vec3::new(angle.cos() * reach, angle.sin() * reach, height)
        };
        for (material, inner, outer) in [(Material::Hull, 0.88, 1.0), (Material::Glow, 0.85, 0.88)] {
            self.paint(material);
            for index in 0..SEGMENTS {
                let next = (index + 1) % SEGMENTS;
                let ring = |height: f32| [at(index, radius * inner, height), at(next, radius * inner, height), at(next, radius * outer, height), at(index, radius * outer, height)];
                self.cuboid(ring(z), ring(z + 0.035));
            }
        }
        if pylons {
            self.paint(Material::Hull);
            for step in 0..3 {
                let angle = (step as f32 / 3.0 + 0.08) * std::f32::consts::TAU;
                let (x, y) = (angle.cos(), angle.sin());
                let foot = [x * radius * 1.12, y * radius * 1.12, floor];
                let knee = [x * radius * 1.1, y * radius * 1.1, (floor + z) * 0.5];
                let head = [x * radius * 0.97, y * radius * 0.97, z + 0.01];
                self.beam(foot, knee, 0.022, 0.022);
                self.beam(knee, head, 0.018, 0.018);
                self.frustum([foot[0], foot[1]], [floor - 0.01, floor + 0.03], [0.05, 0.03], 10);
            }
        }
    }

    /// A Survey Directorate dock's arms: two long, low sealed ceramic hulls down the north and
    /// south sides, rounded at both ends, each with a lit waterline and the team's band, the
    /// open slip between them.
    fn survey_dock_arms(&mut self) {
        for side in [-1.0_f32, 1.0] {
            let middle = side * 0.405;
            let outline: Vec<[f32; 2]> = rounded_outline(0.09, [-0.495, 0.495], 0.085).into_iter().map(|[across, along]| [along, middle + across]).collect();
            self.paint(Material::Glow);
            self.prism(&outline, [-0.5, -0.47], [0.9, 0.94]);
            self.paint(Material::Hull);
            self.prism(&outline, [-0.47, -0.32], [0.94, 0.85]);
            self.paint(Material::Trim);
            self.prism(&outline, [-0.4, -0.38], [0.9, 0.9]);
            self.paint(Material::Glow);
            self.moving(motion::PULSE, [0.0; 3], |mesh| {
                for x in [-0.47_f32, 0.47] {
                    mesh.block([x - 0.015, middle - 0.015, -0.33], [x + 0.015, middle + 0.015, -0.3]);
                }
            });
        }
    }

    /// A Survey Directorate lens pod standing at `center` on the floor at `z`: a gold-foiled
    /// collar under a sealed lens with a black-glass face.
    fn survey_station(&mut self, center: [f32; 2], z: f32, radius: f32, height: f32) {
        let at = |share: f32| z + height * share;
        self.paint(Material::Panel);
        self.frustum(center, [at(0.0), at(0.25)], [radius * 0.8, radius], 8);
        self.paint(Material::Hull);
        self.frustum(center, [at(0.25), at(0.8)], [radius, radius * 0.7], 8);
        self.paint(Material::Glass);
        self.frustum(center, [at(0.8), at(1.0)], [radius * 0.7, radius * 0.2], 8);
    }

    /// A Survey Directorate flat ring: a ceramic annulus from `inner` to `outer` about `center`,
    /// from `z[0]` to `z[1]`, in `segments`, its inner edge lit if `lit`.
    fn survey_ring(&mut self, center: [f32; 2], z: [f32; 2], inner: f32, outer: f32, segments: usize, lit: bool) {
        let at = |index: usize, reach: f32, height: f32| {
            let angle = 0.3 + index as f32 / segments as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + angle.cos() * reach, center[1] + angle.sin() * reach, height)
        };
        let lip = if lit { inner + (outer - inner) * 0.2 } else { inner };
        let parts: &[(Material, f32, f32)] = if lit { &[(Material::Hull, lip, outer), (Material::Glow, inner, lip)] } else { &[(Material::Hull, inner, outer)] };
        for &(material, from, to) in parts {
            self.paint(material);
            for index in 0..segments {
                let next = (index + 1) % segments;
                let ring = |height: f32| [at(index, from, height), at(next, from, height), at(next, to, height), at(index, to, height)];
                self.cuboid(ring(z[0]), ring(z[1]));
            }
        }
    }

    /// A Survey Directorate extractor of `tier` (0 to 2): a low collar floating over a ring of
    /// light, open over a glowing bore, with legs curving up to a hub over it, from which a gold
    /// spindle turns down into the deposit. Nothing about it stands tall or closed: it reads as a
    /// drill from any distance, where the generator reads as a tower.
    fn survey_extractor(&mut self, tier: usize) {
        let collar = [0.42_f32, 0.46, 0.48][tier];
        let hub = [0.16_f32, 0.24, 0.32][tier];
        let outline = ellipse([0.0, 0.0], [collar, collar], 16);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, -0.47], [0.84, 0.92]);
        self.survey_ring([0.0, 0.0], [-0.47, -0.32], 0.21, collar, 12, true);
        self.paint(Material::Trim);
        self.prism(&outline, [-0.41, -0.38], [1.01, 1.01]);
        self.paint(Material::Glass);
        self.frustum([0.0, 0.0], [-0.47, -0.45], [0.215, 0.215], 12);
        self.paint(Material::Glow);
        self.frustum([0.0, 0.0], [-0.45, -0.43], [0.15, 0.11], 12);
        let legs = if tier == 2 { 4 } else { 3 };
        self.paint(Material::Hull);
        for step in 0..legs {
            let angle = (step as f32 / legs as f32 + 1.0 / 12.0) * std::f32::consts::TAU;
            let (x, y) = (angle.cos(), angle.sin());
            let foot = [x * collar * 0.78, y * collar * 0.78, -0.33];
            let knee = [x * collar * 0.66, y * collar * 0.66, hub - 0.14];
            let head = [x * 0.08, y * 0.08, hub - 0.02];
            self.beam(foot, knee, 0.03, 0.026);
            self.beam(knee, head, 0.026, 0.022);
        }
        self.frustum([0.0, 0.0], [hub - 0.06, hub + 0.04], [0.1, 0.085], 10);
        self.paint(Material::Trim);
        self.frustum([0.0, 0.0], [hub + 0.04, hub + 0.075], [0.085, 0.05], 10);
        for ring in 0..tier {
            let z = -0.24 + (hub + 0.2) * (ring as f32 + 1.0) / (tier as f32 + 1.5);
            self.survey_ring([0.0, 0.0], [z, z + 0.025], 0.11, 0.2 - 0.03 * ring as f32, 10, true);
        }
        self.moving(motion::SPIN, [0.0; 3], |mesh| {
            mesh.paint(Material::Panel);
            mesh.frustum([0.0, 0.0], [-0.4, hub - 0.06], [0.025, 0.055], 8);
            for vane in 0..3 {
                let angle = vane as f32 / 3.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos(), angle.sin());
                mesh.beam([x * 0.03, y * 0.03, -0.34], [x * 0.12 - y * 0.05, y * 0.12 + x * 0.05, -0.12], 0.012, 0.028);
            }
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [-0.44, -0.4], [0.004, 0.025], 8);
        });
    }

    /// A Survey Directorate generator of `tier` (0 to 2): a sealed disc floating over a ring of
    /// light, and on it a tall column of light caged in ceramic ribs, wrapped in a stack of
    /// floating rings that narrow toward its glowing crown and turn slowly, each with a gold node,
    /// the nodes set round in a spiral.
    fn survey_generator(&mut self, tier: usize) {
        let base = [0.4_f32, 0.44, 0.47][tier];
        let core = [0.1_f32, 0.12, 0.15][tier];
        let top = [0.36_f32, 0.39, 0.41][tier];
        let outline = ellipse([0.0, 0.0], [base, base], 16);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, -0.47], [0.84, 0.92]);
        self.paint(Material::Hull);
        self.prism(&outline, [-0.47, -0.37], [0.96, 1.0]);
        self.prism(&outline, [-0.37, -0.35], [1.0, 0.9]);
        self.paint(Material::Trim);
        self.prism(&outline, [-0.43, -0.41], [1.008, 1.008]);
        self.paint(Material::Panel);
        self.frustum([0.0, 0.0], [-0.35, -0.34], [core * 2.2, core * 2.0], 12);
        self.paint(Material::Glow);
        self.frustum([0.0, 0.0], [-0.34, top], [core * 0.8, core * 0.8], 10);
        self.paint(Material::Hull);
        for rib in 0..6 {
            let angle = rib as f32 / 6.0 * std::f32::consts::TAU;
            self.frustum([angle.cos() * core, angle.sin() * core], [-0.34, top], [0.022, 0.022], 4);
        }
        self.frustum([0.0, 0.0], [top, top + 0.05], [core * 1.35, core * 1.1], 10);
        self.paint(Material::Trim);
        self.frustum([0.0, 0.0], [top - 0.035, top], [core * 1.3, core * 1.3], 10);
        self.paint(Material::Glow);
        self.frustum([0.0, 0.0], [top + 0.05, top + 0.09], [core * 1.1, core * 0.45], 10);
        let rings = [3, 4, 4][tier];
        let widest = base * [0.86_f32, 0.78, 0.68][tier];
        let narrowest = core * 2.1;
        for ring in 0..rings {
            let share = ring as f32 / (rings - 1) as f32;
            let z = -0.24 + (top - 0.14 + 0.24) * share;
            let outer = widest + (narrowest - widest) * share;
            self.moving(motion::SPIN, [0.0; 3], |mesh| {
                mesh.survey_ring([0.0, 0.0], [z, z + 0.03], outer * 0.76, outer, 8, ring == 0);
                mesh.paint(Material::Panel);
                let angle = ring as f32 * 1.1;
                let (x, y) = (angle.cos() * outer, angle.sin() * outer);
                mesh.block([x - 0.025, y - 0.025, z - 0.01], [x + 0.025, y + 0.025, z + 0.04]);
            });
        }
    }

    fn frustum(&mut self, center: [f32; 2], z: [f32; 2], radius: [f32; 2], sides: usize) {
        let sides = round_sides(sides, radius[0].max(radius[1]));
        // The small offset keeps vertices off the axes, which dots rely on when zoomed out.
        let point = |index: usize, radius: f32, z: f32| {
            let angle = 0.3 + index as f32 / sides as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + angle.cos() * radius, center[1] + angle.sin() * radius, z)
        };
        let part_center = Vec3::new(center[0], center[1], (z[0] + z[1]) * 0.5);
        for index in 0..sides {
            let next = (index + 1) % sides;
            if radius[1] > 0.0 {
                self.face(&[point(index, radius[0], z[0]), point(next, radius[0], z[0]), point(next, radius[1], z[1]), point(index, radius[1], z[1])], part_center);
            } else {
                self.face(&[point(index, radius[0], z[0]), point(next, radius[0], z[0]), Vec3::new(center[0], center[1], z[1])], part_center);
            }
        }
        let ring = |radius: f32, z: f32| (0..sides).map(|index| point(index, radius, z)).collect::<Vec<_>>();
        if radius[0] > 0.0 {
            self.face(&ring(radius[0], z[0]), part_center);
        }
        if radius[1] > 0.0 {
            self.face(&ring(radius[1], z[1]), part_center);
        }
    }
}

/// One side of a bow, from `start` round to its tip at the front of the box, bending toward
/// `control`, as `[half width, y]` for `MeshBuilder::hull`, not including `start`.
fn bow(start: [f32; 2], control: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let tip = [0.015, 0.5];
    (1..=steps)
        .map(|step| {
            let along = step as f32 / steps as f32;
            let rest = 1.0 - along;
            std::array::from_fn(|axis| rest * rest * start[axis] + 2.0 * rest * along * control[axis] + along * along * tip[axis])
        })
        .collect()
}

/// A hull's side with straight sides from `stern` to `bow_start`, and a bow from there.
fn side(stern: &[[f32; 2]], bow_start: [f32; 2], control: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let mut side = stern.to_vec();
    side.push(bow_start);
    side.extend(bow(bow_start, control, steps));
    side
}

/// A Survey Directorate hull's side, `half` wide, as `[half width, y]` from the stern to the
/// bow for `MeshBuilder::survey_hull`: a rounded stern, straight sides, and from `bow_start` a
/// blunt, round bow, a quarter ellipse to the front of the box, where the Garrison's are
/// sharp.
fn survey_side(half: f32, bow_start: f32) -> Vec<[f32; 2]> {
    let corner = half * 0.6;
    let mut side: Vec<[f32; 2]> = (0..=2)
        .map(|step| {
            let angle = -std::f32::consts::FRAC_PI_2 * (1.0 - step as f32 / 2.0);
            [half - corner + corner * angle.cos(), -0.5 + corner + corner * angle.sin()]
        })
        .collect();
    for step in 0..=4 {
        let angle = std::f32::consts::FRAC_PI_2 * step as f32 / 4.0;
        side.push([(half * angle.cos()).max(0.012), bow_start + (0.5 - bow_start) * angle.sin()]);
    }
    side
}

/// Whether the Survey Directorate's ships are single round hulls (true) or carry slim side
/// floats as catamarans and trimarans (false). Cody wasn't sure of the floats (2026-12-12), so
/// both are kept until he picks; the one not picked goes.
const MONOHULL: bool = true;

fn build_shape(shape: Shape, mesh: &mut MeshBuilder) {
    match shape {
        Shape::Cube => mesh.block([-0.5; 3], [0.5; 3]),
        // A broad walking figure, the one unit that must never be missed: a team-colored chest
        // with a glowing core, a backpack, shoulder pads, an arm either side with a gun in the
        // right, and a helmet with a glowing visor.
        Shape::Commander => {
            mesh.prism(&[[-0.26, -0.15], [0.26, -0.15], [0.3, 0.04], [0.2, 0.2], [-0.2, 0.2], [-0.3, 0.04]], [-0.08, 0.3], [0.75, 1.0]);
            mesh.paint(Material::Glow);
            mesh.block([-0.07, 0.17, 0.08], [0.07, 0.215, 0.2]);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.17, -0.3, 0.0], [0.17, -0.13, 0.3], 0.04);
            mesh.paint(Material::Glow);
            for x in [-0.08_f32, 0.08] {
                mesh.block([x - 0.035, -0.315, 0.07], [x + 0.035, -0.295, 0.24]);
            }
            mesh.paint(Material::Hull);
            for x in [-0.37_f32, 0.37] {
                mesh.bevel([x - 0.09, -0.13, 0.16], [x + 0.09, 0.13, 0.34], 0.06);
                mesh.beam([x, 0.0, 0.18], [x, 0.08, 0.02], 0.06, 0.06);
            }
            mesh.bevel([-0.43, 0.06, -0.08], [-0.31, 0.24, 0.04], 0.03);
            // The build emitter on the end of its left forearm, which its build beam leaves from.
            mesh.paint(Material::Metal);
            mesh.body(-0.37, &[[0.23, 0.045, 0.045, -0.02], [0.3, 0.035, 0.035, -0.02]], 6);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [-0.37, 0.32, -0.02], |mesh| mesh.body(-0.37, &[[0.3, 0.028, 0.028, -0.02], [0.34, 0.012, 0.012, -0.02]], 6));
            mesh.paint(Material::Metal);
            mesh.bevel([0.31, 0.0, -0.04], [0.45, 0.28, 0.1], 0.03);
            mesh.moving(motion::RECOIL, [0.38, 0.0, 0.03], |mesh| mesh.body(0.38, &[[0.26, 0.04, 0.04, 0.03], [0.5, 0.032, 0.032, 0.03]], 6));
            mesh.flash([0.38, 0.47, 0.03], 0.06);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.11, -0.08, 0.3], [0.11, 0.12, 0.48], 0.04);
            mesh.paint(Material::Glow);
            mesh.block([-0.09, 0.12, 0.37], [0.09, 0.14, 0.43]);
        }
        // A pelvis and two legs, each a thigh, a shin, and a foot pointing the way it walks.
        Shape::CommanderLegs => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.21, -0.12, -0.16], [0.21, 0.1, -0.06], 0.03);
            for x in [-0.17_f32, 0.17] {
                mesh.moving(motion::SWING, [x, 0.0, -0.12], |mesh| {
                    mesh.paint(Material::Hull);
                    mesh.beam([x, 0.0, -0.12], [x, 0.06, -0.3], 0.075, 0.07);
                    mesh.paint(Material::Metal);
                    mesh.beam([x, 0.06, -0.3], [x, -0.02, -0.45], 0.06, 0.055);
                    mesh.block([x - 0.05, 0.02, -0.34], [x + 0.05, 0.12, -0.26]);
                    mesh.paint(Material::Hull);
                    mesh.bevel([x - 0.08, -0.1, -0.5], [x + 0.08, 0.17, -0.42], 0.025);
                });
            }
        }
        // Tracks with fenders either side of a hull with a sloped front, and a team-colored deck.
        Shape::EngineerHull => {
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for (low, high) in [(-0.46_f32, -0.26_f32), (0.26, 0.46)] {
                mesh.bevel([low, -0.46, -0.5], [high, 0.44, -0.28], 0.04);
            }
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for (low, high) in [(-0.48_f32, -0.24_f32), (0.24, 0.48)] {
                mesh.block([low, -0.46, -0.28], [high, 0.44, -0.25]);
            }
            mesh.cuboid(
                [Vec3::new(-0.27, -0.42, -0.46), Vec3::new(0.27, -0.42, -0.46), Vec3::new(0.27, 0.42, -0.46), Vec3::new(-0.27, 0.42, -0.46)],
                [Vec3::new(-0.27, -0.42, -0.18), Vec3::new(0.27, -0.42, -0.18), Vec3::new(0.27, 0.2, -0.18), Vec3::new(-0.27, 0.2, -0.18)],
            );
            mesh.paint(Material::Trim);
            mesh.bevel([-0.23, -0.42, -0.18], [0.23, -0.12, -0.13], 0.02);
        }
        // A team-colored turntable carrying a jointed arm, with a tool at its end that glows at work.
        Shape::Engineer => mesh.engineer_arms(1),
        // A narrow two-legged walker, with a gun in its weapons bay and its fabrication bay raised.
        Shape::Bot => {
            mesh.bevel([-0.22, -0.18, -0.02], [0.22, 0.18, 0.36], 0.05);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.2, -0.18, 0.36], [0.2, -0.02, 0.4], 0.02);
            mesh.bevel([-0.36, -0.14, 0.18], [-0.22, 0.12, 0.4], 0.04);
            mesh.bevel([0.22, -0.14, 0.18], [0.36, 0.12, 0.4], 0.04);
            mesh.beam([-0.3, 0.0, 0.2], [-0.3, 0.28, 0.12], 0.05, 0.05);
            mesh.beam([0.3, -0.02, 0.2], [0.3, 0.2, 0.18], 0.06, 0.06);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.3, 0.18, 0.18], |mesh| mesh.beam([0.3, 0.18, 0.18], [0.3, 0.5, 0.18], 0.045, 0.045));
            mesh.flash([0.3, 0.47, 0.18], 0.05);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.1, -0.08, 0.36], [0.1, 0.1, 0.5], 0.03);
            mesh.paint(Material::Glow);
            mesh.block([-0.07, 0.1, 0.41], [0.07, 0.12, 0.45]);
        }
        // Two legs, each a thigh, a shin, and a foot.
        Shape::BotLegs => {
            mesh.paint(Material::Metal);
            mesh.block([-0.17, -0.08, -0.08], [0.17, 0.08, -0.02]);
            for x in [-0.2_f32, 0.2] {
                mesh.moving(motion::SWING, [x, 0.0, -0.05], |mesh| {
                    mesh.paint(Material::Metal);
                    mesh.beam([x, 0.0, -0.05], [x, 0.05, -0.27], 0.06, 0.055);
                    mesh.beam([x, 0.05, -0.27], [x, -0.02, -0.44], 0.05, 0.045);
                    mesh.paint(Material::Hull);
                    mesh.bevel([x - 0.07, -0.08, -0.5], [x + 0.07, 0.14, -0.43], 0.02);
                });
            }
        }
        // Splayed legs and broad toe plates carry the heavy walker's shoulder guns.
        Shape::HeavyWalkerLegs => {
            mesh.paint(Material::Metal);
            mesh.bevel([-0.23, -0.10, -0.10], [0.23, 0.10, 0.02], 0.03);
            for side in [-1.0_f32, 1.0] {
                let hip = [side * 0.18, 0.0, -0.05];
                let knee = [side * 0.34, 0.15, -0.25];
                let ankle = [side * 0.36, -0.07, -0.43];
                mesh.moving(motion::SWING, hip, |mesh| {
                    mesh.paint(Material::Hull);
                    mesh.beam(hip, knee, 0.094, 0.075);
                    mesh.paint(Material::Metal);
                    mesh.beam(knee, ankle, 0.069, 0.058);
                    mesh.paint(Material::Trim);
                    mesh.bevel([knee[0] - 0.083, 0.09, -0.30], [knee[0] + 0.083, 0.22, -0.20], 0.026);
                    mesh.paint(Material::Hull);
                    mesh.bevel([ankle[0] - 0.11, -0.17, -0.50], [ankle[0] + 0.11, 0.24, -0.41], 0.043);
                });
            }
        }
        // A hull with a sloped front and an engine grille, between tracks under fenders.
        Shape::TankHull => {
            // Separate track pods stay visible either side of the round, swivelling turret.
            for side in [-1.0_f32, 1.0] {
                let x = side * 0.295;
                mesh.paint(Material::Metal);
                mesh.moving(motion::TREAD, [0.0; 3], |mesh| mesh.bevel([x - 0.088, -0.49, -0.50], [x + 0.088, 0.39, -0.27], 0.057));
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.095, -0.43, -0.29], [x + 0.095, 0.29, -0.17], 0.043);
                mesh.paint(Material::Trim);
                mesh.bevel([x - 0.085, 0.15, -0.18], [x + 0.085, 0.28, -0.15], 0.025);
            }
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [Vec3::new(-0.234, -0.47, -0.44), Vec3::new(0.234, -0.47, -0.44), Vec3::new(0.234, 0.36, -0.44), Vec3::new(-0.234, 0.36, -0.44)],
                [Vec3::new(-0.234, -0.47, -0.1), Vec3::new(0.234, -0.47, -0.1), Vec3::new(0.234, 0.12, -0.1), Vec3::new(-0.234, 0.12, -0.1)],
            );
            mesh.paint(Material::Metal);
            for y in [-0.42_f32, -0.35, -0.28] {
                mesh.block([-0.11, y - 0.022, -0.1], [0.11, y + 0.022, -0.085]);
            }
        }
        // A team-colored turret with a sloped front, a mantlet, a long gun with a muzzle brake,
        // and a hatch.
        Shape::Tank => {
            // A rounded cast turret in team colors: round from above, where the heavy tank's is
            // a long wedge.
            mesh.frustum([0.0, -0.06], [-0.1, 0.1], [0.22, 0.16], 12);
            mesh.frustum([0.0, -0.06], [0.1, 0.13], [0.16, 0.1], 12);
            mesh.paint(Material::Metal);
            mesh.block([-0.07, 0.13, -0.04], [0.07, 0.19, 0.07]);
            mesh.moving(motion::RECOIL, [0.0, 0.16, 0.015], |mesh| {
                mesh.body(0.0, &[[0.17, 0.034, 0.034, 0.015], [0.43, 0.03, 0.03, 0.015]], 6);
                mesh.body(0.0, &[[0.43, 0.046, 0.046, 0.015], [0.49, 0.046, 0.046, 0.015]], 6);
            });
            mesh.flash([0.0, 0.47, 0.015], 0.06);
            mesh.paint(Material::Hull);
            mesh.frustum([0.08, -0.15], [0.13, 0.18], [0.05, 0.045], 8);
        }
        Shape::HeavyTankHull => {
            // A wide slab, wider than it is long: tracks out to the edges, under skirts.
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for (low, high) in [(-0.47_f32, -0.31_f32), (0.31, 0.47)] {
                mesh.bevel([low, -0.46, -0.5], [high, 0.3, -0.26], 0.05);
            }
            // Armored skirts over the upper run of the tracks, team-colored along their length:
            // the heavy tank's mark from above.
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for (low, high) in [(-0.49_f32, -0.29_f32), (0.29, 0.49)] {
                mesh.bevel([low, -0.44, -0.38], [high, 0.28, -0.2], 0.02);
            }
            mesh.paint(Material::Trim);
            for (low, high) in [(-0.48_f32, -0.31_f32), (0.31, 0.48)] {
                mesh.block([low, -0.42, -0.2], [high, 0.26, -0.17]);
            }
            // The body, with a long sloped front.
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [Vec3::new(-0.31, -0.44, -0.46), Vec3::new(0.31, -0.44, -0.46), Vec3::new(0.31, 0.32, -0.46), Vec3::new(-0.31, 0.32, -0.46)],
                [Vec3::new(-0.31, -0.44, -0.06), Vec3::new(0.31, -0.44, -0.06), Vec3::new(0.31, 0.06, -0.06), Vec3::new(-0.31, 0.06, -0.06)],
            );
            // Engine grilles on the back deck.
            mesh.paint(Material::Panel);
            for y in [-0.39_f32, -0.31, -0.23] {
                mesh.block([-0.2, y - 0.025, -0.06], [0.2, y + 0.025, -0.05]);
            }
        }
        Shape::HeavyTank => {
            // A wide wedge, sharp in front and long behind, over the gun's mantlet.
            mesh.paint(Material::Hull);
            mesh.prism(&[[-0.24, -0.42], [0.24, -0.42], [0.3, -0.12], [0.3, 0.02], [0.14, 0.18], [-0.14, 0.18], [-0.3, 0.02], [-0.3, -0.12]], [-0.06, 0.16], [1.0, 0.85]);
            mesh.paint(Material::Metal);
            mesh.block([-0.1, 0.13, -0.02], [0.1, 0.2, 0.11]);
            mesh.moving(motion::RECOIL, [0.0, 0.18, 0.045], |mesh| {
                mesh.body(0.0, &[[0.18, 0.046, 0.046, 0.045], [0.44, 0.038, 0.038, 0.045]], 6);
                mesh.body(0.0, &[[0.43, 0.058, 0.058, 0.045], [0.5, 0.058, 0.058, 0.045]], 6);
            });
            mesh.flash([0.0, 0.46, 0.045], 0.07);
            // A commander's cupola, a vision slit, and a stowage rack at the end of the bustle.
            mesh.paint(Material::Hull);
            mesh.frustum([0.1, -0.16], [0.14, 0.22], [0.07, 0.06], 8);
            mesh.paint(Material::Glass);
            mesh.block([-0.16, 0.12, 0.07], [-0.06, 0.135, 0.1]);
            mesh.paint(Material::Panel);
            mesh.block([-0.2, -0.47, -0.02], [0.2, -0.41, 0.1]);
        }
        Shape::HoverHull => {
            // A rounded oval: a rectangle with deep round corners, the only vehicle without
            // corners.
            let (half_width, corner) = (0.346_f32, 0.2_f32);
            let mut outline = Vec::new();
            for (cx, cy, from) in [(half_width - corner, 0.5 - corner, 0.0_f32), (corner - half_width, 0.5 - corner, 90.0), (corner - half_width, corner - 0.5, 180.0), (half_width - corner, corner - 0.5, 270.0)] {
                for step in 0..=4 {
                    let angle = (from + step as f32 * 22.5).to_radians();
                    outline.push([cx + angle.cos() * corner, cy + angle.sin() * corner]);
                }
            }
            mesh.paint(Material::Metal);
            mesh.prism(&outline, [-0.5, -0.36], [0.92, 1.0]);
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.36, -0.1], [0.9, 0.8]);
            // Two big fan ducts in the team's colors at the stern.
            for x in [-0.15_f32, 0.15] {
                mesh.paint(Material::Metal);
                mesh.beam([x, -0.28, -0.1], [x, -0.34, 0.0], 0.02, 0.02);
                mesh.paint(Material::Trim);
                mesh.body(x, &[[-0.47, 0.13, 0.13, -0.02], [-0.34, 0.13, 0.13, -0.02]], 10);
                mesh.paint(Material::Panel);
                mesh.body(x, &[[-0.485, 0.095, 0.095, -0.02], [-0.465, 0.095, 0.095, -0.02]], 10);
            }
        }
        Shape::WheeledHull => {
            // Long and narrow, twice as long as it is wide, on six wheels.
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for x in [-0.19_f32, 0.19] {
                for y in [-0.36_f32, -0.17, 0.32] {
                    mesh.bevel([x - 0.045, y - 0.075, -0.5], [x + 0.045, y + 0.075, -0.32], 0.02);
                }
            }
            // Fenders over the wheels.
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for x in [-0.19_f32, 0.19] {
                for y in [-0.265_f32, 0.32] {
                    let reach = if y < 0.0 { 0.19 } else { 0.09 };
                    mesh.block([x - 0.05, y - reach, -0.32], [x + 0.05, y + reach, -0.29]);
                }
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.15, -0.48, -0.44], [0.15, 0.48, -0.28], 0.02);
            mesh.bevel([-0.14, -0.48, -0.28], [0.14, 0.22, -0.22], 0.02);
            // The cab in front, with its windscreen, and a pedestal on the bed for what it carries.
            mesh.bevel([-0.14, 0.24, -0.28], [0.14, 0.46, -0.06], 0.03);
            mesh.paint(Material::Trim);
            mesh.block([-0.1, 0.27, -0.06], [0.1, 0.43, -0.045]);
            mesh.paint(Material::Glass);
            mesh.block([-0.11, 0.46, -0.18], [0.11, 0.475, -0.1]);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.08], [-0.22, -0.16], [0.09, 0.08], 8);
        }
        Shape::HeavyArtillery => {
            // A sloped casemate in armor, with a team-colored roof, and a very long barrel.
            mesh.paint(Material::Hull);
            mesh.bevel([-0.17, -0.42, -0.16], [0.17, 0.1, 0.06], 0.04);
            mesh.paint(Material::Trim);
            mesh.block([-0.13, -0.38, 0.06], [0.13, 0.02, 0.075]);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.06], [-0.08, 0.04], [0.08, 0.07], 8);
            mesh.moving(motion::RECOIL, [0.0, 0.0, -0.02], |mesh| {
                mesh.beam([0.0, 0.0, -0.02], [0.0, 0.48, 0.16], 0.055, 0.055);
                for x in [-0.055_f32, 0.055] {
                    mesh.beam([x, 0.04, 0.04], [x, 0.22, 0.1], 0.025, 0.025);
                }
            });
            mesh.flash([0.0, 0.48, 0.16], 0.07);
        }
        Shape::MissileRack => {
            // A long, low box of missile tubes along the bed, in the team's colors, tilted up a
            // little to fire, with the tubes' caps at its front end.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.1], [-0.27, -0.22], [0.08, 0.07], 6);
            mesh.paint(Material::Trim);
            let (back, front) = ([0.0, -0.4, -0.18], [0.0, 0.2, -0.08]);
            mesh.beam(back, front, 0.09, 0.07);
            let along = (Vec3::from(front) - Vec3::from(back)).normalize();
            let up = Vec3::X.cross(along).normalize();
            mesh.paint(Material::Panel);
            for x in [-0.05_f32, 0.0, 0.05] {
                for lift in [-0.035_f32, 0.035] {
                    let cap = Vec3::from(front) + Vec3::X * x + up * lift;
                    mesh.beam(cap.to_array(), (cap + along * 0.02).to_array(), 0.02, 0.025);
                    mesh.launcher_mouth((cap + along * 0.02).to_array(), 0.025);
                }
            }
            mesh.paint(Material::Metal);
            for y in [-0.3_f32, -0.15, 0.0] {
                let at = Vec3::from(back).lerp(Vec3::from(front), (y + 0.4) / 0.6);
                mesh.block([-0.095, at.y - 0.015, at.z + 0.06], [0.095, at.y + 0.015, at.z + 0.075]);
            }
        }
        // A narrow tracked carriage with spades at the back, to brace against the recoil.
        Shape::ArtilleryHull => {
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for (low, high) in [(-0.21_f32, -0.13_f32), (0.13, 0.21)] {
                mesh.bevel([low, -0.3, -0.5], [high, 0.12, -0.3], 0.03);
            }
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for (low, high) in [(-0.227_f32, -0.12_f32), (0.12, 0.227)] {
                mesh.block([low, -0.32, -0.3], [high, 0.14, -0.27]);
            }
            mesh.bevel([-0.14, -0.44, -0.46], [0.14, 0.12, -0.22], 0.03);
            // A team-colored ammunition locker on the back deck.
            mesh.paint(Material::Trim);
            mesh.bevel([-0.11, -0.42, -0.22], [0.11, -0.28, -0.17], 0.02);
            mesh.paint(Material::Metal);
            for x in [-0.1_f32, 0.1] {
                mesh.beam([x, -0.4, -0.3], [x * 1.4, -0.465, -0.44], 0.03, 0.02);
            }
        }
        // A team-colored gun shield over a cradle, and a long barrel reaching far ahead, with
        // its recoil cylinder above it.
        Shape::Artillery => {
            mesh.bevel([-0.15, -0.14, -0.22], [0.15, 0.02, 0.04], 0.03);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.08, -0.36, -0.22], [0.08, -0.12, -0.06], 0.03);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.18], [-0.06, 0.02], [0.06, 0.055], 8);
            mesh.moving(motion::RECOIL, [0.0, -0.2, -0.06], |mesh| {
                mesh.beam([0.0, -0.2, -0.06], [0.0, 0.47, 0.14], 0.04, 0.04);
                mesh.beam([0.0, -0.1, 0.0], [0.0, 0.14, 0.07], 0.022, 0.022);
            });
            mesh.flash([0.0, 0.47, 0.14], 0.06);
            // A wide gun shield across the barrel, leaning back.
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [Vec3::new(-0.25, 0.02, -0.2), Vec3::new(0.25, 0.02, -0.2), Vec3::new(0.25, 0.06, -0.2), Vec3::new(-0.25, 0.06, -0.2)],
                [Vec3::new(-0.22, -0.01, 0.06), Vec3::new(0.22, -0.01, 0.06), Vec3::new(0.22, 0.03, 0.06), Vec3::new(-0.22, 0.03, 0.06)],
            );
        }
        // A starter workshop with a single jib crane at the side of its open yard.
        Shape::Factory => {
            mesh.factory_floor();

            // Walls down the long sides, north and south, with the team's stripe along the top.
            for y in [-0.5_f32, 0.36] {
                mesh.paint(Material::Hull);
                mesh.bevel([-0.44, y, -0.44], [0.44, y + 0.14, -0.14], 0.03);
                mesh.paint(Material::Trim);
                mesh.block([-0.44, y, -0.14], [0.44, y + 0.14, -0.1]);
            }
            // The counterweight sits over the service wall. Its short jib reaches in from one side.
            mesh.paint(Material::Metal);
            mesh.frustum([0.14, 0.415], [-0.1, 0.18], [0.077, 0.055], 8);
            mesh.beam([0.14, 0.425, 0.08], [0.02, 0.15, 0.26], 0.023, 0.022);
            mesh.paint(Material::Trim);
            mesh.beam([0.16, 0.46, 0.20], [-0.025, 0.055, 0.28], 0.047, 0.045);
            mesh.paint(Material::Hull);
            mesh.bevel([0.065, 0.35, 0.12], [0.22, 0.495, 0.28], 0.027);
            mesh.paint(Material::Metal);
            mesh.block([-0.049, 0.041, 0.075], [0.005, 0.09, 0.26]);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([-0.049, 0.041, 0.045], [0.005, 0.09, 0.075]));
            // A smokestack at the west end of the north wall.
            mesh.paint(Material::Metal);
            mesh.frustum([-0.36, 0.43], [-0.1, 0.42], [0.05, 0.04], 6);
        }
        // A pump rig over the deposit: a team-colored pad, a glowing well head, and a walking
        // beam on an A-frame that nods as it pumps.
        Shape::Extractor => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.38], [0.5, 0.44], 6);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.38, -0.35], [0.43, 0.41], 6);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.24], [-0.35, -0.14], [0.08, 0.06], 6);
            mesh.paint(Material::Metal);
            for x in [-0.14_f32, 0.14] {
                for y in [-0.16_f32, 0.06] {
                    mesh.beam([x, y, -0.35], [x * 0.15, -0.05, 0.2], 0.018, 0.018);
                }
            }
            mesh.moving(motion::SWING, [0.01, -0.05, 0.22], |mesh| {
                mesh.paint(Material::Trim);
                mesh.block([-0.05, -0.38, 0.18], [0.05, 0.28, 0.26]);
                mesh.block([-0.06, 0.22, 0.02], [0.06, 0.32, 0.28]);
                mesh.paint(Material::Metal);
                mesh.block([-0.09, -0.44, 0.04], [0.09, -0.32, 0.2]);
            });
        }
        // A generator hall with a glowing window, and a cooling tower beside it, pinched at the
        // waist, with the team's band round its top.
        Shape::Generator => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.42], 0.02);
            mesh.bevel([-0.46, -0.4, -0.42], [-0.06, 0.3, -0.02], 0.03);
            mesh.paint(Material::Trim);
            mesh.block([-0.47, -0.41, -0.02], [-0.05, 0.31, 0.03]);
            mesh.paint(Material::Glow);
            mesh.block([-0.4, 0.3, -0.3], [-0.12, 0.31, -0.2]);
            mesh.paint(Material::Metal);
            mesh.beam([-0.06, -0.05, -0.2], [0.04, -0.05, -0.2], 0.04, 0.04);
            mesh.paint(Material::Hull);
            mesh.frustum([0.24, 0.0], [-0.42, 0.22], [0.25, 0.16], 10);
            mesh.frustum([0.24, 0.0], [0.22, 0.46], [0.16, 0.2], 10);
            mesh.paint(Material::Trim);
            mesh.frustum([0.24, 0.0], [0.3, 0.4], [0.185, 0.205], 10);
            mesh.paint(Material::Glow);
            mesh.frustum([0.24, 0.0], [0.44, 0.47], [0.17, 0.17], 10);
        }
        Shape::EnergyStorage => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.49, -0.47, -0.5], [0.49, 0.47, -0.36], 0.05);
            // Three insulated capacitor banks share a bus across their rear terminals.
            for x in [-0.30_f32, 0.0, 0.30] {
                mesh.paint(Material::Trim);
                mesh.bevel([x - 0.12, -0.37, -0.36], [x + 0.12, 0.35, 0.18], 0.04);
                mesh.paint(Material::Panel);
                mesh.bevel([x - 0.105, -0.35, 0.18], [x + 0.105, 0.33, 0.22], 0.025);
                mesh.paint(Material::Glow);
                mesh.block([x - 0.046, -0.27, 0.22], [x + 0.046, 0.025, 0.24]);
                mesh.paint(Material::Hull);
                mesh.frustum([x, 0.22], [0.22, 0.36], [0.055, 0.055], 8);
                mesh.frustum([x, 0.22], [0.265, 0.295], [0.082, 0.082], 8);
            }
            mesh.paint(Material::Metal);
            mesh.bevel([-0.36, 0.175, 0.36], [0.36, 0.265, 0.405], 0.014);
        }
        Shape::Sonar => {
            let float = [[-0.2, -0.36], [0.2, -0.36], [0.4, 0.0], [0.2, 0.36], [-0.2, 0.36], [-0.4, 0.0]];
            mesh.paint(Material::Hull);
            mesh.prism(&float, [-0.5, -0.3], [0.85, 1.0]);
            mesh.paint(Material::Trim);
            mesh.prism(&float, [-0.3, -0.26], [0.98, 0.9]);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.26, 0.32], [0.05, 0.035], 6);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
                for z in [-0.02_f32, 0.16] {
                    mesh.frustum([0.0, 0.0], [z, z + 0.04], [0.17, 0.17], 10);
                }
            });
            mesh.paint(Material::Trim);
            mesh.ball([0.0, 0.0, 0.38], 0.09, 8, 4);
        }
        Shape::DeepScan => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.36], [0.48, 0.42], 8);
            mesh.paint(Material::Metal);
            for index in 0..3 {
                let angle = index as f32 / 3.0 * std::f32::consts::TAU + 0.3;
                mesh.beam([angle.cos() * 0.34, angle.sin() * 0.34, -0.36], [angle.cos() * 0.12, angle.sin() * 0.12, -0.05], 0.025, 0.025);
            }
            mesh.paint(Material::Trim);
            mesh.ball([0.0, 0.0, 0.16], 0.3, 10, 6);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [0.12, 0.2], [0.305, 0.305], 14);
        }
        Shape::Footing => {
            mesh.paint(Material::Panel);
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
        }
        Shape::Apron => {
            mesh.paint(Material::Panel);
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.1]);
            // The team's marks at the corners.
            mesh.paint(Material::Trim);
            for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let (corner_x, corner_y) = (0.47 * x, 0.47 * y);
                mesh.block([corner_x.min(corner_x - 0.16 * x), corner_y.min(corner_y - 0.04 * y), 0.1], [corner_x.max(corner_x - 0.16 * x), corner_y.max(corner_y - 0.04 * y), 0.5]);
                mesh.block([corner_x.min(corner_x - 0.04 * x), corner_y.min(corner_y - 0.16 * y), 0.1], [corner_x.max(corner_x - 0.04 * x), corner_y.max(corner_y - 0.16 * y), 0.5]);
            }
        }
        Shape::Storage => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.49, -0.32, -0.5], [0.49, 0.32, -0.37], 0.06);
            for x in [-0.235_f32, 0.235] {
                mesh.paint(Material::Hull);
                mesh.frustum([x, 0.0], [-0.37, 0.12], [0.22, 0.22], 12);
                mesh.paint(Material::Metal);
                mesh.frustum([x, 0.0], [-0.17, -0.12], [0.23, 0.23], 12);
                mesh.paint(Material::Trim);
                mesh.frustum([x, 0.0], [0.12, 0.28], [0.23, 0.09], 12);
                mesh.paint(Material::Metal);
                mesh.frustum([x, 0.0], [0.28, 0.345], [0.065, 0.065], 8);
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.30, -0.052, 0.34], [0.30, 0.052, 0.415], 0.02);
        }
        // A stepped plinth with a team-colored ring, for turrets to stand on.
        Shape::PointDefenseBase => mesh.defense_ring(),
        Shape::PointDefenseBaseT2 => {
            mesh.defense_ring();
            for (x, y) in [(-0.37_f32, -0.37_f32), (0.37, -0.37), (0.37, 0.37), (-0.37, 0.37)] {
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.12, y - 0.12, -0.5], [x + 0.12, y + 0.12, -0.2], 0.04);
                mesh.paint(Material::Trim);
                mesh.block([x - 0.05, y - 0.05, -0.2], [x + 0.05, y + 0.05, -0.16]);
            }
        }
        Shape::HeavyDefenseBase => {
            let eight = |radius: f32| -> Vec<[f32; 2]> {
                (0..8).map(|side| { let angle = (side as f32 + 0.5) * std::f32::consts::FRAC_PI_4; [radius * angle.cos(), radius * angle.sin()] }).collect()
            };
            mesh.paint(Material::Hull);
            mesh.prism(&eight(0.5), [-0.5, -0.32], [1.0, 0.9]);
            mesh.paint(Material::Trim);
            mesh.prism(&eight(0.4), [-0.32, -0.25], [1.0, 0.95]);
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.25, -0.05], [0.3, 0.26], 8);
            // A buttress against each side.
            for (x, y) in [(0.0_f32, 0.38_f32), (0.38, 0.0), (0.0, -0.38), (-0.38, 0.0)] {
                let (half_x, half_y) = if x == 0.0 { (0.09, 0.1) } else { (0.1, 0.09) };
                mesh.paint(Material::Hull);
                mesh.bevel([x - half_x, y - half_y, -0.34], [x + half_x, y + half_y, -0.14], 0.04);
            }
        }
        Shape::AntiAirMount => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.05], [0.18, 0.14], 8);
            for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                mesh.paint(Material::Metal);
                mesh.beam([x * 0.1, y * 0.1, -0.2], [x * 0.4, y * 0.4, -0.45], 0.05, 0.04);
                mesh.paint(Material::Trim);
                mesh.bevel([x * 0.41 - 0.08, y * 0.41 - 0.08, -0.5], [x * 0.41 + 0.08, y * 0.41 + 0.08, -0.42], 0.02);
            }
        }
        Shape::FlakPit => {
            // Low revetments open onto the central turntable from both ends.
            mesh.paint(Material::Panel);
            mesh.frustum([0.0, 0.0], [-0.50, -0.44], [0.46, 0.45], 8);
            for side in [-1.0_f32, 1.0] {
                let x = side * 0.36;
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.095, -0.36, -0.47], [x + 0.095, 0.36, -0.25], 0.058);
                mesh.paint(Material::Trim);
                mesh.bevel([x - 0.065, -0.27, -0.26], [x + 0.065, -0.05, -0.23], 0.018);
            }
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.44, -0.18], [0.27, 0.17], 8);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.18, -0.07], [0.20, 0.20], 8);
        }
        Shape::SamOutriggers => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.05], [0.24, 0.2], 8);
            for (x, y) in [(0.0_f32, 1.0_f32), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)] {
                // An arm out to a pad, along x or along y.
                let (across, along) = (0.09, 0.33);
                let (arm_x, arm_y) = if x == 0.0 { (across, along * 0.5) } else { (along * 0.5, across) };
                let middle = [x * (0.16 + along * 0.5), y * (0.16 + along * 0.5)];
                mesh.paint(Material::Hull);
                mesh.block([middle[0] - arm_x, middle[1] - arm_y, -0.5], [middle[0] + arm_x, middle[1] + arm_y, -0.3]);
                mesh.paint(Material::Trim);
                mesh.bevel([x * 0.4 - 0.1 - x.abs() * 0.0, y * 0.4 - 0.1, -0.5], [x * 0.4 + 0.1, y * 0.4 + 0.1, -0.24], 0.03);
            }
        }
        Shape::ArtilleryPad => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.3, -0.3, -0.5], [0.3, 0.46, -0.36], 0.03);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.36, -0.3], [0.27, 0.25], 8);
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.3, -0.05], [0.2, 0.17], 8);
            for x in [-1.0_f32, 1.0] {
                // A trail back to a spade, and shells stacked beside the pad.
                mesh.paint(Material::Metal);
                mesh.beam([x * 0.14, -0.2, -0.34], [x * 0.4, -0.43, -0.45], 0.045, 0.04);
                mesh.paint(Material::Trim);
                mesh.bevel([x * 0.4 - 0.09, -0.5, -0.5], [x * 0.4 + 0.09, -0.4, -0.36], 0.02);
                mesh.paint(Material::Hull);
                mesh.bevel([x * 0.41 - 0.08, 0.06, -0.5], [x * 0.41 + 0.08, 0.4, -0.36], 0.02);
                mesh.paint(Material::Metal);
                mesh.block([x * 0.41 - 0.05, 0.1, -0.36], [x * 0.41 + 0.05, 0.36, -0.33]);
            }
        }
        // A team-colored turret with a sloped front, a long gun, and a sensor with a glowing eye.
        // A fast buggy, twice as long as it is wide, whose team color is the radar dish turning
        // at its back and a stripe down its nose.
        Shape::LandScout => {
            mesh.paint(Material::Metal);
            for x in [-0.215_f32, 0.215] {
                for y in [-0.3_f32, 0.3] {
                    mesh.bevel([x - 0.05, y - 0.09, -0.5], [x + 0.05, y + 0.09, -0.3], 0.03);
                }
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.17, -0.46, -0.42], [0.17, 0.46, -0.26], 0.04);
            mesh.bevel([-0.13, -0.1, -0.26], [0.13, 0.16, -0.12], 0.03);
            mesh.paint(Material::Glass);
            mesh.block([-0.11, 0.16, -0.22], [0.11, 0.175, -0.15]);
            mesh.paint(Material::Trim);
            mesh.block([-0.07, 0.17, -0.26], [0.07, 0.44, -0.25]);
            // Its gun is a `Shape::PintleGun` of its own on the cab's roof, which turns to aim.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.3], [-0.26, 0.2], [0.025, 0.02], 6);
            mesh.paint(Material::Trim);
            mesh.moving(motion::SPIN, [0.0, -0.3, 0.0], |mesh| {
                mesh.cuboid(
                    [Vec3::new(-0.2, -0.32, 0.16), Vec3::new(0.2, -0.32, 0.16), Vec3::new(0.2, -0.29, 0.16), Vec3::new(-0.2, -0.29, 0.16)],
                    [Vec3::new(-0.2, -0.28, 0.32), Vec3::new(0.2, -0.28, 0.32), Vec3::new(0.2, -0.25, 0.32), Vec3::new(-0.2, -0.25, 0.32)],
                );
            });
        }
        // A broad, low body under a rack of four grenade tubes on its back, raised over its
        // shoulders: from above, four barrels side by side, where the light walker is a small
        // body with a head and one gun arm.
        Shape::GrenadierWalker => {
            mesh.bevel([-0.3, -0.16, -0.02], [0.3, 0.2, 0.24], 0.06);
            // The rack's housing, in the team's colors, behind and over the body.
            mesh.cuboid(
                [Vec3::new(-0.3, -0.34, 0.1), Vec3::new(0.3, -0.34, 0.1), Vec3::new(0.3, -0.1, 0.2), Vec3::new(-0.3, -0.1, 0.2)],
                [Vec3::new(-0.3, -0.3, 0.3), Vec3::new(0.3, -0.3, 0.3), Vec3::new(0.3, -0.06, 0.4), Vec3::new(-0.3, -0.06, 0.4)],
            );
            mesh.paint(Material::Metal);
            // Four tubes, each with a heavy ring at its mouth, which all four fire from in turn.
            mesh.moving(motion::RECOIL, [0.0, -0.1, 0.3], |mesh| {
                for x in [-0.21_f32, -0.07, 0.07, 0.21] {
                    mesh.body(
                        x,
                        &[[-0.3, 0.055, 0.055, 0.27], [0.12, 0.055, 0.055, 0.43]],
                        6,
                    );
                    mesh.body(
                        x,
                        &[[0.04, 0.066, 0.066, 0.4], [0.14, 0.066, 0.066, 0.432]],
                        6,
                    );
                }
            });
            for x in [-0.21_f32, -0.07, 0.07, 0.21] {
                mesh.flash([x, 0.14, 0.44], 0.055);
            }
            // A stub arm either side, to steady it, and a visor low on its front.
            mesh.paint(Material::Hull);
            for x in [-0.4_f32, 0.4] {
                mesh.bevel([x - 0.08, -0.1, 0.0], [x + 0.08, 0.14, 0.2], 0.04);
            }
            mesh.paint(Material::Glow);
            mesh.block([-0.12, 0.2, 0.1], [0.12, 0.215, 0.16]);
        }
        // A big glowing dome on a low mount, ringed in the team's colors, over most of a carrier.
        Shape::ShieldEmitter => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.2, -0.32, -0.22], [0.2, 0.16, -0.12], 0.03);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, -0.08], [-0.12, -0.07], [0.31, 0.3], 16);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
                mesh.frustum([0.0, -0.08], [-0.07, 0.02], [0.28, 0.25], 16);
                mesh.frustum([0.0, -0.08], [0.02, 0.1], [0.25, 0.17], 16);
                mesh.frustum([0.0, -0.08], [0.1, 0.14], [0.17, 0.0], 16);
            });
        }
        Shape::HeavyWalker => {
            // Narrow waist below the armored shoulder yoke exposes the articulated knees.
            mesh.paint(Material::Metal);
            mesh.bevel([-0.15, -0.13, -0.06], [0.15, 0.12, 0.14], 0.035);
            mesh.paint(Material::Trim);
            mesh.prism(&[[-0.26, -0.18], [0.26, -0.18], [0.33, 0.03], [0.18, 0.20], [-0.18, 0.20], [-0.33, 0.03]], [0.09, 0.30], [0.78, 1.0]);
            mesh.paint(Material::Hull);
            for x in [-0.4_f32, 0.4] {
                mesh.bevel([x - 0.1, -0.19, 0.065], [x + 0.1, 0.18, 0.31], 0.055);
            }
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, 0.16, 0.14], |mesh| {
                for x in [-0.4_f32, 0.4] {
                    mesh.body(x, &[[0.16, 0.05, 0.05, 0.14], [0.48, 0.042, 0.042, 0.14]], 6);
                }
            });
            mesh.flash([0.4, 0.47, 0.14], 0.07);
            mesh.flash([-0.4, 0.47, 0.14], 0.07);
            // Its shield: an emitter on each shoulder.
            mesh.paint(Material::Glow);
            for x in [-0.25_f32, 0.25] {
                mesh.ball([x, -0.04, 0.32], 0.055, 6, 3);
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.1, -0.04, 0.3], [0.1, 0.14, 0.44], 0.03);
            mesh.paint(Material::Glow);
            mesh.block([-0.08, 0.14, 0.35], [0.08, 0.155, 0.4]);
        }
        Shape::SiegeWalker => {
            mesh.bevel([-0.3, -0.26, -0.04], [0.3, 0.2, 0.3], 0.06);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.26, -0.24, 0.3], [0.26, 0.02, 0.34], 0.02);
            mesh.bevel([-0.27, 0.2, -0.02], [0.27, 0.27, 0.24], 0.03);
            mesh.bevel([-0.36, -0.14, 0.18], [-0.18, 0.1, 0.34], 0.03);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.18, -0.1, 0.38], |mesh| {
                mesh.body(0.18, &[[-0.12, 0.085, 0.085, 0.38], [0.2, 0.08, 0.08, 0.38], [0.5, 0.06, 0.06, 0.38]], 8);
            });
            mesh.flash([0.18, 0.48, 0.38], 0.09);
            mesh.paint(Material::Glow);
            mesh.block([-0.22, 0.27, 0.12], [0.06, 0.28, 0.17]);
        }
        Shape::TorpedoBoat => {
            // A wedge, wide and square at the stern: a fast planing boat, the only one so short
            // and so wide.
            mesh.hull(&[[0.208, -0.5], [0.208, -0.167], [0.015, 0.5]], 0.05);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.1, -0.375, -0.2], [0.1, -0.146, -0.06], 0.03);
            mesh.paint(Material::Metal);
            for x in [-0.17_f32, 0.17] {
                mesh.body(x, &[[-0.46, 0.03, 0.03, -0.19], [-0.2, 0.03, 0.03, -0.19]], 6);
            }
            mesh.frustum([0.0, -0.26], [-0.06, 0.2], [0.015, 0.01], 6);
            // A team-colored chevron on the foredeck, pointing ahead.
            mesh.paint(Material::Trim);
            mesh.prism(&[[-0.142, -0.042], [0.0, 0.092], [0.0, 0.375]], [-0.2, -0.15], [1.0, 1.0]);
            mesh.prism(&[[0.0, 0.092], [0.142, -0.042], [0.0, 0.375]], [-0.2, -0.15], [1.0, 1.0]);
            mesh.paint(Material::Glow);
            mesh.ball([0.0, -0.26, 0.21], 0.025, 6, 3);
        }
        Shape::HeavyPointDefense => {
            mesh.prism(&[[-0.26, -0.3], [0.26, -0.3], [0.32, -0.02], [0.2, 0.18], [-0.2, 0.18], [-0.32, -0.02]], [-0.05, 0.3], [1.0, 0.85]);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, 0.16, 0.12], |mesh| {
                for (dx, dz) in [(-0.045_f32, 0.0_f32), (0.045, 0.0), (0.0, 0.07), (0.0, -0.05)] {
                    mesh.body(dx, &[[0.16, 0.026, 0.026, 0.12 + dz], [0.48, 0.022, 0.022, 0.12 + dz]], 5);
                }
            });
            mesh.flash([0.0, 0.47, 0.12], 0.08);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.12, -0.24, 0.3], [0.12, 0.0, 0.42], 0.03);
            mesh.paint(Material::Glow);
            mesh.block([-0.1, 0.0, 0.34], [0.1, 0.012, 0.38]);
        }
        // A tiltrotor: a team-colored cargo body with a glazed cockpit and a ramp at the back,
        // stub wings, and a ducted rotor at each wingtip, its blades turning.
        Shape::Transport => {
            mesh.body(0.0, &[[-0.46, 0.07, 0.06, 0.02], [-0.3, 0.12, 0.11, 0.02], [0.22, 0.13, 0.12, 0.02], [0.38, 0.1, 0.09, 0.0], [0.48, 0.04, 0.04, -0.02]], 8);
            mesh.paint(Material::Glass);
            mesh.body(0.0, &[[0.3, 0.05, 0.03, 0.1], [0.4, 0.07, 0.045, 0.08], [0.46, 0.025, 0.02, 0.04]], 6);
            mesh.paint(Material::Panel);
            mesh.block([-0.08, -0.47, -0.07], [0.08, -0.42, 0.06]);
            mesh.paint(Material::Hull);
            mesh.wings(0.1, 0.24, [-0.08, 0.12], [-0.06, 0.08], [0.022, 0.012], 0.05);
            mesh.fin(0.0, [-0.46, -0.32], 0.1, [-0.46, -0.38], 0.28, 0.015);
            for x in [-0.34_f32, 0.34] {
                mesh.paint(Material::Metal);
                mesh.frustum([x, 0.0], [0.0, 0.1], [0.15, 0.15], 12);
                mesh.paint(Material::Panel);
                mesh.frustum([x, 0.0], [0.1, 0.104], [0.125, 0.125], 12);
                mesh.paint(Material::Trim);
                mesh.moving(motion::SPIN, [x, 0.0, 0.0], |mesh| {
                    mesh.block([x - 0.12, -0.018, 0.104], [x + 0.12, 0.018, 0.118]);
                    mesh.block([x - 0.018, -0.12, 0.104], [x + 0.018, 0.12, 0.118]);
                });
            }
            mesh.paint(Material::Glow);
            mesh.block([-0.05, 0.43, 0.04], [0.05, 0.45, 0.07]);
        }
        Shape::Wall => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, 0.25], 0.04);
            mesh.paint(Material::Trim);
            mesh.block([-0.5, -0.5, 0.25], [0.5, 0.5, 0.33]);
            mesh.paint(Material::Hull);
            for x in [-0.33_f32, 0.0, 0.33] {
                mesh.block([x - 0.1, -0.5, 0.33], [x + 0.1, 0.5, 0.5]);
            }
        }
        Shape::PointDefense => {
            mesh.prism(&[[-0.2, -0.26], [0.2, -0.26], [0.26, -0.02], [0.16, 0.16], [-0.16, 0.16], [-0.26, -0.02]], [-0.05, 0.28], [1.0, 0.85]);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, 0.12, 0.12], |mesh| mesh.body(0.0, &[[0.12, 0.048, 0.048, 0.12], [0.47, 0.04, 0.04, 0.12]], 6));
            mesh.flash([0.0, 0.46, 0.12], 0.06);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.08, -0.2, 0.28], [0.08, 0.0, 0.4], 0.03);
            mesh.paint(Material::Glow);
            mesh.block([-0.06, 0.0, 0.32], [0.06, 0.012, 0.36]);
        }
        // A tracer: a glowing slug along x, the way it flies, brightest at its nose.
        // A round's white-hot streak along x: drawn stretched out along its flight.
        Shape::Shell => {
            mesh.paint(Material::Glow);
            mesh.ball([0.0; 3], 0.5, 8, 4);
        }
        // A round: a dark metal body along x, stepping in to its nose, with its base aglow.
        Shape::Round => {
            mesh.paint(Material::Metal);
            mesh.beam([-0.38, 0.0, 0.0], [0.2, 0.0, 0.0], 0.5, 0.5);
            mesh.beam([0.2, 0.0, 0.0], [0.38, 0.0, 0.0], 0.36, 0.36);
            mesh.beam([0.38, 0.0, 0.0], [0.5, 0.0, 0.0], 0.18, 0.18);
            mesh.paint(Material::Glow);
            mesh.beam([-0.5, 0.0, 0.0], [-0.38, 0.0, 0.0], 0.42, 0.42);
        }
        Shape::Missile => {
            mesh.beam([0.0, -0.5, 0.0], [0.0, 0.3, 0.0], 0.12, 0.12);
            mesh.beam([0.0, 0.3, 0.0], [0.0, 0.5, 0.0], 0.06, 0.06);
            mesh.block([-0.3, -0.5, -0.04], [0.3, -0.3, 0.04]);
            mesh.block([-0.04, -0.5, -0.3], [0.04, -0.3, 0.3]);
        }
        // A broken pile: a few tilted slabs.
        Shape::Wreck => {
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.25]);
            mesh.beam([-0.4, -0.35, -0.2], [0.35, -0.1, 0.3], 0.14, 0.1);
            mesh.beam([0.25, 0.35, -0.2], [-0.2, 0.05, 0.15], 0.12, 0.09);
        }
        // Scenery: bark and dead wood are painted as the body (the instance's hull color),
        // leaves in its own color, so that each tree can be tinted apart.
        Shape::Tree => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                mesh.paint(Material::Hull);
                mesh.frustum([0.0, 0.0], [-0.5, -0.24], [0.08, 0.06], 6);
                mesh.paint(Material::Trim);
                mesh.frustum([0.0, 0.0], [-0.36, 0.0], [0.5, 0.14], 8);
                mesh.frustum([0.0, 0.0], [-0.12, 0.24], [0.42, 0.1], 8);
                mesh.frustum([0.0, 0.0], [0.1, 0.5], [0.32, 0.0], 7);
            });
        }
        Shape::Broadleaf => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                mesh.paint(Material::Hull);
                mesh.frustum([0.0, 0.0], [-0.5, -0.05], [0.09, 0.06], 6);
                mesh.beam([0.0, 0.0, -0.18], [0.17, 0.08, 0.02], 0.035, 0.035);
                mesh.beam([0.0, 0.0, -0.14], [-0.15, -0.07, 0.04], 0.03, 0.03);
                mesh.paint(Material::Trim);
                mesh.ball([0.0, 0.0, 0.12], 0.33, 8, 4);
                mesh.ball([0.17, 0.09, 0.02], 0.25, 7, 4);
                mesh.ball([-0.16, -0.07, 0.05], 0.26, 7, 4);
                mesh.ball([0.03, -0.18, 0.24], 0.22, 7, 4);
            });
        }
        Shape::Palm => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                mesh.paint(Material::Hull);
                // A trunk curving up and over in four rings, narrowing as it goes.
                let trunk = [[0.0, 0.0, -0.46], [0.03, 0.0, -0.22], [0.08, 0.0, 0.02], [0.14, 0.0, 0.22]];
                for (index, pair) in trunk.windows(2).enumerate() {
                    let half = 0.05 - index as f32 * 0.008;
                    mesh.beam(pair[0], pair[1], half, half);
                }
                let crown = [0.14, 0.0, 0.24];
                mesh.ball(crown, 0.06, 6, 3);
                mesh.paint(Material::Trim);
                for index in 0..7 {
                    let angle = 0.4 + index as f32 / 7.0 * std::f32::consts::TAU;
                    let (x, y) = (angle.cos(), angle.sin());
                    let mid = [crown[0] + x * 0.2, crown[1] + y * 0.2, crown[2] + 0.06];
                    let tip = [crown[0] * 0.5 + x * 0.36, y * 0.42, crown[2] - 0.12];
                    mesh.beam(crown, mid, 0.05, 0.012);
                    mesh.beam(mid, tip, 0.04, 0.01);
                }
            });
        }
        Shape::Shrub => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                mesh.ball([0.0, 0.0, -0.08], 0.4, 8, 4);
                mesh.ball([0.22, 0.14, -0.02], 0.27, 7, 3);
                mesh.ball([-0.22, 0.1, -0.06], 0.27, 7, 3);
                mesh.ball([0.02, -0.22, 0.02], 0.26, 7, 3);
            });
        }
        Shape::Snag => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                mesh.paint(Material::Hull);
                mesh.frustum([0.0, 0.0], [-0.5, 0.32], [0.12, 0.05], 6);
                mesh.frustum([0.0, 0.0], [0.32, 0.42], [0.05, 0.0], 5);
                mesh.beam([0.0, 0.0, -0.05], [0.3, 0.06, 0.22], 0.03, 0.03);
                mesh.beam([0.0, 0.0, 0.08], [-0.26, -0.1, 0.3], 0.026, 0.026);
                mesh.beam([0.0, 0.0, 0.2], [0.06, 0.22, 0.38], 0.02, 0.02);
            });
        }
        Shape::Boulder => {
            let outline = [[-0.5, 0.0], [-0.32, -0.4], [0.08, -0.5], [0.44, -0.24], [0.5, 0.18], [0.2, 0.48], [-0.28, 0.42]];
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.5, -0.2], [0.78, 1.0]);
            mesh.prism(&outline, [-0.2, 0.16], [1.0, 0.8]);
            mesh.paint(Material::Trim);
            mesh.prism(&outline, [0.16, 0.5], [0.8, 0.36]);
        }
        Shape::GrassTuft => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                // Blades of uneven length fanning out every which way from one clump.
                for index in 0..7 {
                    let angle = 0.5 + index as f32 * 2.4;
                    let (x, y) = (angle.cos(), angle.sin());
                    let reach = 0.22 + 0.07 * (index % 4) as f32;
                    mesh.beam([x * 0.03, y * 0.03, -0.47], [x * reach, y * reach, 0.44 - 0.12 * (index % 3) as f32], 0.05, 0.012);
                }
            });
        }
        Shape::Flower => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                let heads = [[0.18, 0.05, 0.36], [-0.12, 0.16, 0.3], [-0.06, -0.2, 0.4]];
                for head in heads {
                    mesh.beam([0.0, 0.0, -0.47], head, 0.03, 0.03);
                }
                mesh.paint(Material::Hull);
                for head in heads {
                    mesh.ball(head, 0.07, 5, 2);
                }
            });
        }
        Shape::Pebble => {
            let outline = [[-0.5, -0.1], [-0.2, -0.45], [0.3, -0.35], [0.5, 0.1], [0.15, 0.48], [-0.35, 0.35]];
            mesh.prism(&outline, [-0.5, 0.1], [0.85, 1.0]);
            mesh.prism(&outline, [0.1, 0.5], [1.0, 0.4]);
        }
        Shape::Reed => {
            mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
                let tops = [[0.12, 0.04, 0.44], [-0.1, 0.12, 0.38], [0.02, -0.14, 0.47], [-0.16, -0.06, 0.3]];
                for top in tops {
                    mesh.beam([top[0] * 0.3, top[1] * 0.3, -0.47], top, 0.025, 0.025);
                }
                mesh.paint(Material::Hull);
                for top in tops.iter().take(2) {
                    mesh.beam([top[0] * 0.95, top[1] * 0.95, top[2] - 0.16], [top[0], top[1], top[2] - 0.02], 0.045, 0.045);
                }
            });
        }
        Shape::PodPetal => {
            // A side of a square pod narrowing to its nose: the plate's outer face runs from
            // its foot along y = -0.5 up and in to y = -0.17 under the cap, and it is this
            // thick inward. Its four sides meet edge to edge.
            let (foot, top, thick) = (0.5_f32, 0.17_f32, 0.07_f32);
            let plate = |mesh: &mut MeshBuilder, z: [f32; 2], inset: f32| {
                let at = |z: f32| foot + (top - foot) * (z + 0.5);
                let (low, high) = (at(z[0]) - inset, at(z[1]) - inset);
                let outer = [Vec3::new(-low, -low, z[0]), Vec3::new(low, -low, z[0]), Vec3::new(high, -high, z[1]), Vec3::new(-high, -high, z[1])];
                let inner = outer.map(|corner| corner + Vec3::new(0.0, thick, 0.0));
                mesh.cuboid([outer[0], outer[1], inner[1], inner[0]], [outer[3], outer[2], inner[2], inner[3]]);
            };
            // The scorched heat shield at its foot, the armor, the team's band, and armor again.
            mesh.paint(Material::Metal);
            plate(mesh, [-0.5, -0.36], 0.0);
            mesh.paint(Material::Hull);
            plate(mesh, [-0.36, 0.02], 0.0);
            mesh.paint(Material::Trim);
            plate(mesh, [0.02, 0.16], 0.0);
            mesh.paint(Material::Hull);
            plate(mesh, [0.16, 0.42], 0.0);
            // A rib up the middle, and the hinge's knuckles along the foot.
            mesh.paint(Material::Panel);
            mesh.beam([0.0, -0.45, -0.4], [0.0, -0.19, 0.36], 0.05, 0.025);
            mesh.paint(Material::Metal);
            for x in [-0.3_f32, 0.3] {
                mesh.beam([x - 0.06, -0.46, -0.46], [x + 0.06, -0.46, -0.46], 0.035, 0.035);
            }
            // The latch at its top, reaching in under the cap to lock onto the other three.
            mesh.block([-0.05, -0.16, 0.36], [0.05, 0.05, 0.42]);
        }
        Shape::PodCap => {
            mesh.paint(Material::Hull);
            let square = |half: f32, z: f32| [Vec3::new(-half, -half, z), Vec3::new(half, -half, z), Vec3::new(half, half, z), Vec3::new(-half, half, z)];
            mesh.cuboid(square(0.5, -0.5), square(0.36, 0.05));
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [0.05, 0.3], [0.2, 0.16], 8);
            mesh.paint(Material::Glow);
            mesh.ball([0.0, 0.0, 0.36], 0.1, 8, 4);
        }
        Shape::Gull => {
            // Nose forward along y, wings out along x, from a slim body up to the elbow and then
            // down and back to the tip: the gull's bent wing, seen from above and from the side.
            mesh.paint(Material::Hull);
            mesh.beam([0.0, -0.3, 0.0], [0.0, 0.22, 0.0], 0.05, 0.045);
            mesh.beam([0.0, -0.3, 0.0], [0.0, -0.42, 0.01], 0.04, 0.012);
            for side in [-1.0_f32, 1.0] {
                // A span of wing at `at`, its leading and trailing edges `chord` apart.
                let edge = |at: [f32; 3], chord: f32| {
                    let at = Vec3::from(at);
                    [at + Vec3::new(0.0, chord * 0.5, 0.0), at - Vec3::new(0.0, chord * 0.5, 0.0)]
                };
                let wing = |mesh: &mut MeshBuilder, root: [Vec3; 2], tip: [Vec3; 2]| {
                    let bottom = [root[1], tip[1], tip[0], root[0]];
                    mesh.cuboid(bottom, bottom.map(|corner| corner + Vec3::Z * 0.012));
                };
                let root = edge([side * 0.03, 0.05, 0.0], 0.2);
                let elbow = edge([side * 0.22, 0.04, 0.07], 0.17);
                let near = edge([side * 0.4, -0.06, 0.03], 0.11);
                let tip = edge([side * 0.5, -0.12, 0.01], 0.06);
                mesh.paint(Material::Hull);
                wing(mesh, root, elbow);
                wing(mesh, elbow, near);
                mesh.paint(Material::Trim);
                wing(mesh, near, tip);
            }
        }
        Shape::Slab => {
            let outline = [[-0.5, -0.2], [-0.25, -0.46], [0.2, -0.4], [0.5, -0.05], [0.36, 0.38], [-0.1, 0.46], [-0.44, 0.22]];
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.5, 0.5], [1.0, 0.62]);
        }
        // Rocks from irregular outlines, in bands that meet at an angle, so that they are faceted
        // like broken stone rather than turned like a nut.
        Shape::Rock => {
            let outline = [[-0.5, -0.12], [-0.18, -0.5], [0.3, -0.38], [0.5, 0.1], [0.12, 0.5], [-0.38, 0.34]];
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.5, 0.08], [0.9, 1.0]);
            // The top, where moss grows or the sun bleaches it: the instance's own color.
            mesh.paint(Material::Trim);
            mesh.prism(&outline, [0.08, 0.5], [1.0, 0.3]);
        }
        Shape::ShieldGenerator => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.3], [0.5, 0.42], 8);
            // A collar in the team's colors round the column's foot, where it shows from above:
            // the band up the column flares out, so only its underside faces the camera.
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.3, -0.24], [0.34, 0.3], 8);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.3, 0.2], [0.16, 0.12], 6);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [0.2, 0.35], [0.12, 0.3], 8);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [0.35, 0.5], [0.3, 0.1], 8);
        }
        Shape::MissileLauncher => {
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.15]);
            mesh.paint(Material::Hull);
            mesh.beam([0.0, -0.3, -0.1], [0.0, 0.36, 0.36], 0.18, 0.1);
            mesh.launcher_mouth([0.0, 0.37, 0.37], 0.1);
        }
        // The fleet's mount, large, on a base of its own.
        Shape::MissileDefense => {
            mesh.frustum([0.0, 0.0], [-0.5, -0.25], [0.5, 0.4], 6);
            mesh.missile_defense_mount([0.0, 0.0, -0.25], 0.46);
        }
        // A launch shaft under two door leaves, which slide apart along their rails for each
        // launch and close behind the missile (2026-11-25), with warning lights at its corners
        // and a vent beside it.
        Shape::NukeSilo => {
            mesh.paint(Material::Hull);
            mesh.block([-0.49, -0.49, -0.5], [0.49, 0.49, 0.1]);
            // A band of the team's color round its top, and the rails the leaves run on.
            mesh.paint(Material::Trim);
            mesh.block([-0.5, -0.5, -0.06], [0.5, 0.5, 0.06]);
            for y in [-0.25_f32, 0.21] {
                mesh.block([-0.46, y, 0.1], [0.46, y + 0.04, 0.13]);
            }
            // The shaft's mouth, dark, seen once the leaves are apart.
            mesh.paint(Material::Metal);
            mesh.block([-0.2, -0.2, 0.1], [0.2, 0.2, 0.102]);
            mesh.paint(Material::Glow);
            for (x, y) in [(-0.17_f32, -0.17_f32), (0.17, -0.17), (0.17, 0.17), (-0.17, 0.17)] {
                mesh.block([x - 0.02, y - 0.02, 0.1], [x + 0.02, y + 0.02, 0.104]);
            }
            // The leaves, each half of the mouth, sliding out over the rails.
            for side in [-1.0_f32, 1.0] {
                let (inner, outer) = (0.0_f32, side * 0.21);
                let (low, high) = (inner.min(outer), inner.max(outer));
                mesh.moving(motion::DOOR, [side * 0.22, 0.0, 0.0], |mesh| {
                    mesh.paint(Material::Trim);
                    mesh.block([low, -0.21, 0.1], [high, 0.21, 0.15]);
                    mesh.paint(Material::Panel);
                    let seam = side * 0.03;
                    mesh.block([seam.min(side * 0.006), -0.17, 0.15], [seam.max(side * 0.006), 0.17, 0.16]);
                });
            }
            mesh.paint(Material::Metal);
            mesh.frustum([0.36, 0.38], [0.1, 0.36], [0.09, 0.06], 6);
        }
        Shape::StrategicInterceptorSilo => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, 0.15], [0.5, 0.48], 10);
            for (x, y) in [(-0.22_f32, -0.22_f32), (0.22, -0.22), (-0.22, 0.22), (0.22, 0.22)] {
                mesh.paint(Material::Trim);
                mesh.frustum([x, y], [0.15, 0.5], [0.12, 0.12], 6);
            }
        }
        // A lattice mast over an equipment hut, with a turning antenna on top.
        Shape::Radar => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.4], [0.42, 0.36], 6);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.3, -0.32, -0.4], [-0.02, -0.06, -0.2], 0.02);
            mesh.paint(Material::Metal);
            for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                mesh.beam([x * 0.14, y * 0.14, -0.4], [x * 0.04, y * 0.04, 0.24], 0.014, 0.014);
            }
            for z in [-0.2_f32, 0.02] {
                let half = 0.14 - (z + 0.4) / 0.64 * 0.1;
                mesh.block([-half, -half, z], [half, half, z + 0.02]);
            }
            mesh.paint(Material::Trim);
            mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
                mesh.cuboid(
                    [Vec3::new(-0.42, -0.06, 0.24), Vec3::new(0.42, -0.06, 0.24), Vec3::new(0.42, 0.04, 0.24), Vec3::new(-0.42, 0.04, 0.24)],
                    [Vec3::new(-0.42, 0.06, 0.5), Vec3::new(0.42, 0.06, 0.5), Vec3::new(0.42, 0.16, 0.5), Vec3::new(-0.42, 0.16, 0.5)],
                );
            });
        }
        Shape::StealthGenerator => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, 0.5], [0.3, 0.0], 8);
            mesh.paint(Material::Trim);
            for z in [-0.35_f32, -0.05, 0.25] {
                let radius = 0.5 - (z + 0.5) * 0.4;
                mesh.frustum([0.0, 0.0], [z, z + 0.06], [radius, radius], 12);
            }
        }
        Shape::GeothermalPlant => {
            mesh.frustum([0.0, 0.0], [-0.5, -0.15], [0.48, 0.44], 12);
            for (x, y) in [(-0.22_f32, -0.15_f32), (0.22, -0.15), (0.0, 0.25)] {
                mesh.paint(Material::Metal);
                mesh.frustum([x, y], [-0.15, 0.5], [0.09, 0.06], 8);
            }
        }
        Shape::Fabricator => {
            mesh.block([-0.32, -0.32, -0.5], [0.32, 0.32, 0.35]);
            mesh.paint(Material::Glow);
            for z in [-0.3_f32, 0.0, 0.3] {
                mesh.frustum([0.0, 0.0], [z, z + 0.08], [0.48, 0.48], 12);
            }
            // A team-colored cap over the core.
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [0.38, 0.47], [0.3, 0.22], 12);
        }
        // A fighter: a team-colored body tapering to a point, delta wings, and a swept fin.
        Shape::Aircraft => {
            mesh.body(0.0, &[[-0.46, 0.065, 0.05, 0.0], [-0.2, 0.09, 0.075, 0.0], [0.12, 0.085, 0.07, 0.0], [0.34, 0.05, 0.045, -0.005], [0.5, 0.006, 0.006, -0.01]], 6);
            mesh.paint(Material::Glow);
            mesh.body(0.0, &[[-0.5, 0.05, 0.04, 0.0], [-0.46, 0.062, 0.048, 0.0]], 6);
            mesh.paint(Material::Hull);
            mesh.main_wing(shape, None);
            mesh.wings(0.05, 0.2, [-0.46, -0.32], [-0.47, -0.42], [0.01, 0.004], 0.0);
            mesh.paint(Material::Trim);
            mesh.fin(0.0, [-0.44, -0.22], 0.05, [-0.47, -0.37], 0.28, 0.012);
            mesh.paint(Material::Glass);
            mesh.body(
                0.0,
                &[
                    [0.08, 0.02, 0.012, 0.065],
                    [0.16, 0.042, 0.03, 0.07],
                    [0.27, 0.03, 0.02, 0.058],
                    [0.32, 0.006, 0.005, 0.05],
                ],
                6,
            );
            // Its guns: a cannon in each wing root, fixed to fire ahead.
            mesh.paint(Material::Metal);
            for x in [-0.1_f32, 0.1] {
                mesh.moving(motion::RECOIL, [x, 0.06, -0.02], |mesh| {
                    mesh.beam([x, 0.06, -0.02], [x, 0.3, -0.02], 0.01, 0.01)
                });
                mesh.flash([x, 0.31, -0.02], 0.025);
            }
        }
        Shape::Scout => {
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[-0.5, 0.02, 0.02, 0.03], [-0.25, 0.045, 0.045, 0.01], [0.15, 0.06, 0.055, 0.0], [0.38, 0.045, 0.04, -0.01], [0.5, 0.008, 0.008, -0.02]], 6);
            // Long, straight, narrow wings, set high, for loitering over what it watches.
            mesh.wings(0.04, 0.5, [-0.04, 0.08], [-0.02, 0.05], [0.012, 0.005], 0.04);
            mesh.paint(Material::Trim);
            mesh.fin(0.0, [-0.5, -0.38], 0.02, [-0.5, -0.44], 0.13, 0.01);
            mesh.paint(Material::Hull);
            mesh.wings(0.01, 0.17, [-0.5, -0.43], [-0.5, -0.46], [0.008, 0.004], 0.13);
            mesh.paint(Material::Glow);
            mesh.body(0.0, &[[0.18, 0.025, 0.02, 0.045], [0.3, 0.02, 0.015, 0.035]], 6);
            // The radar disc on its pylon, in team colors.
            mesh.paint(Material::Metal);
            mesh.beam([0.0, -0.16, 0.04], [0.0, -0.16, 0.13], 0.012, 0.035);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, -0.16], [0.13, 0.17], [0.17, 0.17], 14);
        }
        Shape::FighterBomber => {
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[-0.44, 0.07, 0.05, 0.0], [-0.1, 0.09, 0.07, 0.0], [0.2, 0.07, 0.06, 0.0], [0.4, 0.035, 0.035, -0.01], [0.5, 0.006, 0.006, -0.015]], 6);
            // Half a fighter and half a bomber: wings swept back half as far as a fighter's,
            // broad at the root and tapering to the tips, and a swept tailplane.
            mesh.main_wing(shape, Some((Material::Trim, 0.4)));
            mesh.wings(0.06, 0.22, [-0.5, -0.36], [-0.5, -0.45], [0.01, 0.004], 0.0);
            mesh.paint(Material::Trim);
            for x in [-0.075_f32, 0.075] {
                mesh.fin(x, [-0.48, -0.3], 0.04, [-0.5, -0.42], 0.22, 0.01);
            }
            mesh.paint(Material::Glow);
            for x in [-0.035_f32, 0.035] {
                mesh.body(x, &[[-0.5, 0.028, 0.028, 0.0], [-0.44, 0.034, 0.034, 0.0]], 6);
            }
            mesh.paint(Material::Glass);
            mesh.body(0.0, &[[0.14, 0.03, 0.02, 0.06], [0.24, 0.045, 0.035, 0.06], [0.34, 0.025, 0.02, 0.04]], 6);
            mesh.paint(Material::Metal);
            // Bombs and napalm canisters under the wings.
            for x in [-0.3_f32, -0.18, 0.18, 0.3] {
                mesh.body(x, &[[-0.24, 0.008, 0.008, -0.055], [-0.18, 0.028, 0.028, -0.055], [-0.02, 0.028, 0.028, -0.055], [0.04, 0.01, 0.01, -0.055]], 6);
            }
            // Its bomb drops from its belly, and its gun against aircraft, its second weapon, is a
            // cannon along each side of its nose.
            mesh.launcher_mouth([0.0, -0.05, -0.07], 0.04);
            mesh.weapon = 1;
            for x in [-0.062_f32, 0.062] {
                mesh.moving(motion::RECOIL, [x, 0.2, 0.0], |mesh| mesh.beam([x, 0.16, 0.005], [x, 0.4, -0.005], 0.012, 0.012));
                mesh.flash([x, 0.415, -0.005], 0.025);
            }
        }
        // Twin booms: a short central pod with the torpedo slung under it, straight wings with
        // an engine at the front of each boom, and a team-colored tailplane joining the booms.
        // From above the only aircraft with a hole in its outline.
        Shape::TorpedoBomber => {
            // Its torpedo, slung under its belly, drops from there.
            mesh.launcher_mouth([0.0, 0.0, -0.1], 0.04);
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[-0.14, 0.03, 0.03, 0.02], [0.0, 0.075, 0.07, 0.02], [0.3, 0.075, 0.07, 0.01], [0.44, 0.04, 0.035, 0.0], [0.5, 0.012, 0.012, -0.005]], 6);
            for x in [-0.17_f32, 0.17] {
                mesh.paint(Material::Hull);
                mesh.body(x, &[[-0.5, 0.02, 0.022, 0.03], [-0.1, 0.035, 0.035, 0.03], [0.16, 0.05, 0.05, 0.03], [0.24, 0.03, 0.03, 0.03]], 6);
                mesh.paint(Material::Glow);
                mesh.body(x, &[[0.24, 0.03, 0.03, 0.03], [0.27, 0.02, 0.02, 0.03]], 6);
                mesh.paint(Material::Trim);
                mesh.fin(x, [-0.5, -0.4], 0.04, [-0.5, -0.44], 0.17, 0.01);
            }
            mesh.paint(Material::Hull);
            mesh.main_wing(shape, None);
            mesh.paint(Material::Trim);
            mesh.wing_tips(0.05, 0.5, [-0.06, 0.12], [-0.03, 0.07], [0.025, 0.008], 0.03, 0.3);
            mesh.block([-0.19, -0.5, 0.025], [0.19, -0.42, 0.04]);
            mesh.paint(Material::Glass);
            mesh.body(0.0, &[[0.3, 0.045, 0.03, 0.07], [0.4, 0.05, 0.035, 0.06], [0.46, 0.02, 0.016, 0.03]], 6);
            mesh.paint(Material::Metal);
            // The torpedo, long, slung under the pod and reaching back between the booms, with
            // a team-colored warhead and fins.
            mesh.body(0.0, &[[-0.42, 0.006, 0.006, -0.1], [-0.36, 0.038, 0.038, -0.1], [0.16, 0.038, 0.038, -0.1], [0.2, 0.034, 0.034, -0.1]], 6);
            mesh.paint(Material::Trim);
            mesh.body(0.0, &[[0.2, 0.034, 0.034, -0.1], [0.28, 0.008, 0.008, -0.1]], 6);
            mesh.wings(0.0, 0.065, [-0.42, -0.36], [-0.42, -0.39], [0.004, 0.003], -0.1);
            mesh.paint(Material::Metal);
            mesh.beam([0.0, -0.06, -0.06], [0.0, -0.06, -0.02], 0.01, 0.03);
            mesh.beam([0.0, 0.12, -0.06], [0.0, 0.12, -0.02], 0.01, 0.03);
        }
        Shape::Scaffold => {
            mesh.paint(Material::Metal);
            const EDGE: f32 = 0.47;
            const POST: f32 = 0.03;
            for (x, y) in [(-EDGE, -EDGE), (EDGE, -EDGE), (EDGE, EDGE), (-EDGE, EDGE)] {
                mesh.block([x - POST, y - POST, -0.5], [x + POST, y + POST, 0.5]);
            }
            for z in [-0.12_f32, 0.26] {
                mesh.block([-EDGE, -EDGE - 0.015, z - 0.015], [EDGE, -EDGE + 0.015, z + 0.015]);
                mesh.block([-EDGE, EDGE - 0.015, z - 0.015], [EDGE, EDGE + 0.015, z + 0.015]);
                mesh.block([-EDGE - 0.015, -EDGE, z - 0.015], [-EDGE + 0.015, EDGE, z + 0.015]);
                mesh.block([EDGE - 0.015, -EDGE, z - 0.015], [EDGE + 0.015, EDGE, z + 0.015]);
            }
            // Team-colored caps on the posts, and a brace across each side.
            mesh.paint(Material::Trim);
            for (x, y) in [(-EDGE, -EDGE), (EDGE, -EDGE), (EDGE, EDGE), (-EDGE, EDGE)] {
                mesh.block([x - 0.03, y - 0.03, 0.44], [x + 0.03, y + 0.03, 0.5]);
            }
            mesh.paint(Material::Metal);
            mesh.beam([-EDGE + 0.02, -EDGE, -0.48], [EDGE - 0.02, -EDGE, 0.26], 0.012, 0.012);
            mesh.beam([EDGE - 0.02, EDGE, -0.48], [-EDGE + 0.02, EDGE, 0.26], 0.012, 0.012);
        }
        Shape::Fireball => {
            mesh.paint(Material::Fire);
            mesh.ball([0.0; 3], 0.5, 14, 9);
        }
        Shape::Flare => {
            mesh.paint(Material::Glow);
            mesh.ball([0.0; 3], 0.5, 10, 6);
        }
        Shape::Smoke => {
            mesh.ball([-0.15, -0.12, -0.1], 0.3, 7, 5);
            mesh.ball([0.18, -0.05, -0.05], 0.3, 7, 5);
            mesh.ball([0.0, 0.17, 0.12], 0.32, 7, 5);
        }
        Shape::Wake => {
            const SEGMENTS: usize = 12;
            const INNER: f32 = 0.3;
            let at = |index: usize, radius: f32, z: f32| {
                let angle = 0.2 + index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
                Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
            };
            for index in 0..SEGMENTS {
                let next = (index + 1) % SEGMENTS;
                let corners = |z: f32| [at(index, INNER, z), at(next, INNER, z), at(next, 0.5, z), at(index, 0.5, z)];
                mesh.cuboid(corners(-0.5), corners(0.5));
            }
        }
        // A grid, so that it can bend over the ground it lies on.
        Shape::Scar => {
            const SQUARES: usize = 6;
            let at = |index: usize| index as f32 / SQUARES as f32 - 0.5;
            for y in 0..SQUARES {
                for x in 0..SQUARES {
                    let corners = [Vec3::new(at(x), at(y), 0.0), Vec3::new(at(x + 1), at(y), 0.0), Vec3::new(at(x + 1), at(y + 1), 0.0), Vec3::new(at(x), at(y + 1), 0.0)];
                    mesh.face(&corners, Vec3::new(0.0, 0.0, -1.0));
                }
            }
        }
        // A canard delta: a long team-colored body with a long nose, the delta wing set far
        // back, small canard wings near the cockpit, and two engines. From above an arrow,
        // where the interceptor is a triangle.
        Shape::AirSuperiority => {
            mesh.body(0.0, &[[-0.44, 0.05, 0.045, 0.02], [-0.18, 0.07, 0.065, 0.02], [0.1, 0.06, 0.055, 0.0], [0.36, 0.035, 0.035, -0.01], [0.5, 0.005, 0.005, -0.015]], 6);
            for x in [-0.065_f32, 0.065] {
                mesh.paint(Material::Hull);
                mesh.body(x, &[[-0.46, 0.045, 0.04, 0.0], [-0.16, 0.05, 0.045, 0.0], [0.02, 0.03, 0.03, -0.01]], 6);
                mesh.paint(Material::Glow);
                mesh.body(x, &[[-0.5, 0.036, 0.032, 0.0], [-0.46, 0.045, 0.04, 0.0]], 6);
            }
            mesh.paint(Material::Hull);
            mesh.main_wing(shape, Some((Material::Trim, 0.3)));
            mesh.wings(0.04, 0.15, [0.17, 0.3], [0.19, 0.24], [0.01, 0.004], 0.01);
            mesh.paint(Material::Trim);
            for x in [-0.07_f32, 0.07] {
                mesh.fin(x, [-0.46, -0.3], 0.04, [-0.48, -0.4], 0.2, 0.01);
            }
            mesh.paint(Material::Glass);
            mesh.body(
                0.0,
                &[
                    [0.2, 0.018, 0.012, 0.05],
                    [0.28, 0.035, 0.026, 0.055],
                    [0.38, 0.022, 0.016, 0.04],
                    [0.42, 0.005, 0.004, 0.03],
                ],
                6,
            );
            // Its guns: a cannon either side of its nose, fixed to fire ahead.
            mesh.paint(Material::Metal);
            for x in [-0.05_f32, 0.05] {
                mesh.moving(motion::RECOIL, [x, 0.1, -0.01], |mesh| {
                    mesh.beam([x, 0.1, -0.01], [x, 0.3, -0.012], 0.009, 0.009)
                });
                mesh.flash([x, 0.31, -0.012], 0.022);
            }
        }
        // A bomber: a thick team-colored body, straight wings with engines under them, and a glazed nose.
        Shape::Bomber => {
            mesh.body(
                0.0,
                &[
                    [-0.5, 0.03, 0.03, 0.04],
                    [-0.3, 0.09, 0.09, 0.01],
                    [0.1, 0.14, 0.13, 0.0],
                    [0.35, 0.11, 0.1, -0.01],
                    [0.48, 0.04, 0.04, -0.02],
                ],
                6,
            );
            // Its bombs drop from its belly.
            mesh.launcher_mouth([0.0, 0.05, -0.12], 0.06);
            mesh.paint(Material::Hull);
            mesh.main_wing(shape, None);
            mesh.wings(0.02, 0.24, [-0.5, -0.38], [-0.48, -0.42], [0.012, 0.004], 0.04);
            mesh.paint(Material::Trim);
            mesh.fin(0.0, [-0.48, -0.3], 0.07, [-0.5, -0.42], 0.3, 0.014);
            for x in [-0.3_f32, 0.3] {
                mesh.paint(Material::Metal);
                mesh.body(x, &[[-0.12, 0.045, 0.04, -0.03], [0.1, 0.055, 0.05, -0.03], [0.27, 0.035, 0.035, -0.03]], 6);
                mesh.paint(Material::Glow);
                mesh.body(x, &[[-0.17, 0.036, 0.03, -0.03], [-0.12, 0.045, 0.04, -0.03]], 6);
            }
            mesh.paint(Material::Glass);
            mesh.body(0.0, &[[0.28, 0.05, 0.025, 0.09], [0.37, 0.065, 0.04, 0.08], [0.45, 0.03, 0.02, 0.04]], 6);
            mesh.paint(Material::Metal);
        }
        // A gunship: a rounded body tapering into a tail boom, stub wings with rocket pods, a
        // canopy at the nose, and a rotor of four slim team-colored blades.
        Shape::Gunship => {
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[-0.12, 0.11, 0.1, -0.13], [0.05, 0.15, 0.14, -0.12], [0.28, 0.13, 0.12, -0.13], [0.42, 0.08, 0.08, -0.16], [0.49, 0.02, 0.02, -0.18]], 6);
            mesh.body(0.0, &[[-0.5, 0.025, 0.03, -0.07], [-0.12, 0.06, 0.06, -0.1]], 6);
            mesh.paint(Material::Trim);
            mesh.fin(0.0, [-0.5, -0.4], -0.06, [-0.5, -0.45], 0.1, 0.01);
            mesh.wings(0.02, 0.14, [-0.5, -0.43], [-0.49, -0.45], [0.008, 0.004], -0.07);
            mesh.bevel([-0.06, -0.08, -0.01], [0.06, 0.22, 0.03], 0.015);
            mesh.paint(Material::Hull);
            mesh.wings(0.12, 0.33, [-0.02, 0.12], [0.02, 0.1], [0.02, 0.01], -0.15);
            mesh.paint(Material::Metal);
            for x in [-0.31_f32, 0.31] {
                mesh.body(x, &[[-0.06, 0.028, 0.028, -0.19], [0.17, 0.034, 0.034, -0.19], [0.22, 0.016, 0.016, -0.19]], 6);
            }
            mesh.paint(Material::Glass);
            mesh.body(
                0.0,
                &[
                    [0.26, 0.06, 0.03, -0.03],
                    [0.36, 0.085, 0.05, -0.07],
                    [0.46, 0.035, 0.025, -0.13],
                ],
                6,
            );
            // Its guns are a `Shape::ChinTurret` of their own under its nose, which turns to
            // what it fires at.
            mesh.paint(Material::Metal);
            mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
                mesh.paint(Material::Metal);
                mesh.frustum([0.0, 0.0], [0.03, 0.17], [0.05, 0.04], 6);
                mesh.paint(Material::Trim);
                for index in 0..4 {
                    let angle = std::f32::consts::FRAC_PI_4 + index as f32 * std::f32::consts::FRAC_PI_2;
                    let (x, y) = (angle.cos(), angle.sin());
                    mesh.beam([x * 0.06, y * 0.06, 0.14], [x * 0.47, y * 0.47, 0.14], 0.022, 0.007);
                }
            });
        }
        Shape::HeavyGunship => {
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[-0.48, 0.07, 0.07, -0.14], [-0.3, 0.14, 0.13, -0.14], [0.25, 0.14, 0.13, -0.14], [0.4, 0.09, 0.09, -0.17], [0.49, 0.025, 0.025, -0.2]], 6);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.06, -0.34, -0.02], [0.06, 0.32, 0.02], 0.015);
            mesh.fin(0.0, [-0.5, -0.4], -0.08, [-0.5, -0.45], 0.08, 0.012);
            mesh.paint(Material::Hull);
            mesh.wings(0.12, 0.34, [-0.1, 0.06], [-0.07, 0.04], [0.02, 0.01], -0.16);
            // An ammunition pod under each wing tip. Its guns at the ground are a
            // `Shape::ChinTurret` under its nose, and its guns against aircraft a
            // `Shape::DorsalTurret` on its back between the rotors, each of its own, which turn
            // to aim.
            mesh.paint(Material::Metal);
            for x in [-0.32_f32, 0.32] {
                mesh.body(
                    x,
                    &[
                        [-0.14, 0.03, 0.03, -0.2],
                        [0.1, 0.036, 0.036, -0.2],
                        [0.15, 0.018, 0.018, -0.2],
                    ],
                    6,
                );
            }
            mesh.paint(Material::Glass);
            mesh.body(
                0.0,
                &[
                    [0.28, 0.06, 0.03, -0.06],
                    [0.37, 0.08, 0.045, -0.09],
                    [0.46, 0.035, 0.025, -0.15],
                ],
                6,
            );
            mesh.paint(Material::Metal);
            // A rotor at each end, on a mast.
            for y in [-0.26_f32, 0.24] {
                mesh.moving(motion::SPIN, [0.0, y, 0.0], |mesh| {
                    mesh.paint(Material::Metal);
                    mesh.frustum([0.0, y], [-0.02, 0.15], [0.045, 0.035], 6);
                    mesh.paint(Material::Trim);
                    for index in 0..4 {
                        let angle = std::f32::consts::FRAC_PI_4 + index as f32 * std::f32::consts::FRAC_PI_2;
                        let (x, dy) = (angle.cos(), angle.sin());
                        mesh.beam([x * 0.045, y + dy * 0.045, 0.13], [x * 0.24, y + dy * 0.24, 0.13], 0.018, 0.006);
                    }
                });
            }
        }
        // The largest aircraft with wings: a long body, a long, straight team-colored wing
        // with four engines slung under it, and a tailplane with twin fins. Where the bomber's
        // body is team-colored and its wing armor, this is the other way round.
        Shape::StrategicBomber => {
            mesh.main_wing(shape, None);
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[-0.5, 0.03, 0.03, 0.04], [-0.3, 0.065, 0.065, 0.02], [0.0, 0.08, 0.08, 0.0], [0.3, 0.07, 0.065, -0.01], [0.45, 0.04, 0.035, -0.02], [0.5, 0.01, 0.01, -0.025]], 6);
            mesh.wings(0.03, 0.21, [-0.5, -0.37], [-0.49, -0.43], [0.012, 0.004], 0.04);
            for x in [-0.19_f32, 0.19] {
                mesh.fin(x, [-0.5, -0.4], 0.045, [-0.5, -0.45], 0.2, 0.01);
            }
            for x in [-0.34_f32, -0.18, 0.18, 0.34] {
                mesh.paint(Material::Metal);
                mesh.body(x, &[[-0.08, 0.034, 0.03, -0.035], [0.1, 0.04, 0.036, -0.035], [0.22, 0.028, 0.026, -0.035]], 6);
                mesh.paint(Material::Glow);
                mesh.body(x, &[[-0.12, 0.026, 0.024, -0.035], [-0.08, 0.034, 0.03, -0.035]], 6);
            }
            mesh.paint(Material::Glass);
            mesh.body(
                0.0,
                &[
                    [0.32, 0.03, 0.015, 0.05],
                    [0.39, 0.04, 0.025, 0.045],
                    [0.45, 0.02, 0.01, 0.025],
                ],
                6,
            );
            // Its bomb: the bay's doors, along its belly, which it drops from.
            mesh.paint(Material::Panel);
            mesh.block([-0.04, -0.2, -0.092], [0.04, 0.16, -0.075]);
            mesh.launcher_mouth([0.0, -0.02, -0.095], 0.04);
            // Its guns against aircraft on its tail: a turret on its back, facing aft.
            mesh.dorsal_turret([0.0, -0.4, 0.075], 0.03, true, Material::Trim);
        }
        // An open fork supports the elevated flak barrel. Both cheeks turn with it.
        Shape::FlakGun => {
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.10, 0.005], [0.22, 0.23], 8);
            for x in [-0.205_f32, 0.205] {
                mesh.paint(Material::Trim);
                mesh.bevel([x - 0.065, -0.19, -0.02], [x + 0.065, 0.09, 0.24], 0.045);
            }
            mesh.paint(Material::Hull);
            mesh.block([-0.22, -0.08, 0.065], [0.22, 0.015, 0.145]);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, -0.02, 0.1], |mesh| mesh.beam([0.0, -0.02, 0.1], [0.0, 0.3, 0.38], 0.095, 0.095));
            mesh.flash([0.0, 0.32, 0.4], 0.08);
        }
        Shape::SamLauncher => mesh.sam_rack([0.0, 0.0, -0.1], 1.0),
        // A long barrel laid nearly flat, from a housing at the plot's back out past its edge: a
        // thick breech jacket, a fume extractor halfway, and a broad muzzle brake, all kicking
        // back. An ammunition box behind. The look draws it half again as long and as tall as
        // the plot (`UnitLook::gun_reach`), so it is modeled low in its box to stand where it did.
        Shape::ArtilleryGun => {
            mesh.block([-0.22, -0.42, -0.274], [0.22, -0.04, -0.1]);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, -0.22, -0.158], |mesh| {
                mesh.beam([0.0, -0.22, -0.158], [0.0, 0.485, -0.081], 0.042, 0.027);
                mesh.beam([0.0, -0.22, -0.158], [0.0, 0.04, -0.13], 0.07, 0.045);
                mesh.beam([0.0, 0.17, -0.1155], [0.0, 0.24, -0.1077], 0.06, 0.039);
                mesh.beam([0.0, 0.415, -0.089], [0.0, 0.485, -0.081], 0.075, 0.039);
            });
            mesh.flash([0.0, 0.49, -0.08], 0.07);
            mesh.paint(Material::Hull);
            mesh.block([-0.12, -0.5, -0.1774], [0.12, -0.42, -0.1065]);
        }
        // A dock: two piers with a slip of open water between them, open at both ends, under a crane.
        Shape::NavalFactory => {
            mesh.piers();

            // A crane on rails along the piers, its jib across the slip.
            mesh.paint(Material::Metal);
            for y in [-0.45_f32, 0.37] {
                mesh.block([-0.04, y, -0.32], [0.04, y + 0.08, 0.2]);
            }
            mesh.block([-0.05, -0.45, 0.16], [0.05, 0.45, 0.24]);
            mesh.paint(Material::Trim);
            mesh.block([-0.07, -0.07, 0.06], [0.07, 0.07, 0.16]);
            // A dock office with the team's colors on the north pier.
            mesh.paint(Material::Trim);
            mesh.bevel([-0.42, 0.36, -0.32], [-0.2, 0.48, -0.12], 0.02);
        }
        Shape::Frigate => {
            // Short, with a square stern for its helipad.
            mesh.hull(&side(&[[0.118, -0.5]], [0.118, 0.18], [0.093, 0.41], 2), 0.06);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.07, -0.22, -0.2], [0.07, 0.03, -0.02], 0.03);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.05, -0.06, -0.02], [0.05, 0.03, 0.06], 0.02);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.015], [0.06, 0.38], [0.016, 0.01], 6);
            mesh.block([-0.06, -0.025, 0.28], [0.06, -0.005, 0.3]);
            // Its anti-air gun, on the deckhouse behind the bridge, and its gun on the foredeck,
            // are a `Shape::ShipAntiAir` and a `Shape::DeckGun` of their own, which turn to aim.
            // A team-colored helipad on the stern.
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, -0.345], [-0.2, -0.19], [0.09, 0.09], 12);
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, -0.345], [-0.19, -0.186], [0.05, 0.05], 12);
        }
        Shape::Destroyer => {
            // Long and lean, with a long raked bow.
            mesh.hull(&side(&[[0.076, -0.5]], [0.076, 0.087], [0.065, 0.348], 2), 0.1);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.055, -0.15, -0.2], [0.055, 0.17, -0.03], 0.025);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.045, 0.06, -0.03], [0.045, 0.16, 0.07], 0.02);
            // Its anti-air gun, on the deckhouse behind the bridge, and its guns fore and aft are
            // a `Shape::ShipAntiAir` and `Shape::DeckGun`s of their own, which turn to aim.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.11], [0.07, 0.42], [0.015, 0.009], 6);
            mesh.block([-0.06, 0.1, 0.32], [0.06, 0.12, 0.34]);
            // A big raked funnel behind the tower: a fast ship, low and lean.
            mesh.paint(Material::Hull);
            mesh.beam([0.0, -0.1, -0.06], [0.0, -0.17, 0.16], 0.038, 0.05);
            mesh.paint(Material::Metal);
            mesh.beam([0.0, -0.165, 0.15], [0.0, -0.172, 0.17], 0.033, 0.044);
            // A second funnel behind the first. (Its anti-torpedo charges, like every ship's,
            // leave from the hull under the water, and are not modeled.)
            mesh.paint(Material::Hull);
            mesh.beam([0.0, -0.21, -0.08], [0.0, -0.27, 0.11], 0.032, 0.042);
            mesh.paint(Material::Metal);
            mesh.beam([0.0, -0.266, 0.1], [0.0, -0.272, 0.12], 0.028, 0.037);
            // Torpedo tubes either side, behind the tower.
            for x in [-0.058_f32, 0.058] {
                mesh.beam([x, -0.33, -0.17], [x, -0.23, -0.17], 0.013, 0.013);
            }
        }
        Shape::Cruiser => {
            // Widest amidships, where sponsons carry its radar domes out past its sides.
            mesh.hull(&side(&[[0.105, -0.5], [0.125, -0.2]], [0.125, 0.2], [0.09, 0.4], 2), 0.08);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.09, -0.2, -0.2], [0.09, 0.07, 0.0], 0.035);
            // Its anti-air missiles, the SAM launcher's rack on the quarterdeck, and its gun on the
            // bow are a `Shape::ShipSam` and a `Shape::DeckGun` of their own, which turn to aim.
            // Its cruise missiles: cells under dark hatches in a team-colored deck, forward,
            // which they climb out of.
            for (y0, y1, z) in [(0.12_f32, 0.28_f32, -0.16_f32)] {
                mesh.paint(Material::Trim);
                mesh.block([-0.075, y0, z], [0.075, y1, z + 0.03]);
                mesh.paint(Material::Metal);
                for x in [-0.04_f32, 0.0, 0.04] {
                    mesh.block(
                        [x - 0.014, y0 + 0.02, z + 0.03],
                        [x + 0.014, y1 - 0.02, z + 0.035],
                    );
                    mesh.launcher_mouth([x, (y0 + y1) * 0.5, z + 0.035], 0.03);
                }
            }
            mesh.paint(Material::Trim);
            mesh.bevel([-0.06, -0.06, 0.0], [0.06, 0.05, 0.12], 0.025);
            // Its tactical missile defense: two of the fleet's mount, on the deckhouse aft of the mast.
            for foot in missile_defense_mounts(Shape::Cruiser) {
                mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 40.0);
            }
            // A tall, square block over the bridge, its radar faces in team colors.
            mesh.paint(Material::Hull);
            mesh.bevel([-0.05, -0.04, 0.12], [0.05, 0.04, 0.24], 0.015);
            mesh.paint(Material::Trim);
            mesh.block([-0.052, 0.035, 0.15], [0.052, 0.042, 0.22]);
            // The sponsons, just under the deck so that it covers them inside the hull, and a big
            // team-colored radar dome on each: the fleet's anti-air at a glance, and from above a
            // cross.
            mesh.paint(Material::Hull);
            mesh.block([-0.2, -0.06, -0.26], [0.2, 0.06, -0.21]);
            for x in [-0.175_f32, 0.175] {
                mesh.paint(Material::Metal);
                mesh.frustum([x, 0.0], [-0.21, -0.1], [0.03, 0.025], 6);
                mesh.paint(Material::Trim);
                mesh.ball([x, 0.0, -0.04], 0.08, 7, 4);
            }
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.12], [0.0, 0.4], [0.016, 0.011], 6);
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [Vec3::new(-0.08, -0.14, 0.32), Vec3::new(0.08, -0.14, 0.32), Vec3::new(0.08, -0.11, 0.32), Vec3::new(-0.08, -0.11, 0.32)],
                [Vec3::new(-0.08, -0.11, 0.44), Vec3::new(0.08, -0.11, 0.44), Vec3::new(0.08, -0.08, 0.44), Vec3::new(-0.08, -0.08, 0.44)],
            );
        }
        Shape::Battleship => {
            // Broad, with bulged sides and a faceted bow.
            mesh.hull(&side(&[[0.136, -0.5], [0.163, -0.39]], [0.163, 0.24], [0.152, 0.457], 2), 0.06);
            // A stepped tower amidships, clear of the turrets fore and aft.
            mesh.paint(Material::Hull);
            mesh.bevel([-0.11, -0.22, -0.2], [0.11, 0.02, -0.04], 0.03);
            mesh.bevel([-0.075, -0.17, -0.04], [0.075, 0.0, 0.08], 0.025);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.05, -0.1, 0.08], [0.05, -0.01, 0.18], 0.02);
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, -0.19], [-0.04, 0.12], [0.032, 0.028], 8);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.06], [0.18, 0.44], [0.014, 0.008], 6);
            mesh.block([-0.06, -0.07, 0.34], [0.06, -0.05, 0.36]);
            // Its anti-air, four of the T1 anti-air gun two each side of the tower, are
            // `Shape::ShipAntiAir`s of their own, which turn to aim.
            // Its tactical missile defense: two of the fleet's mount, on the tower behind the bridge.
            for foot in missile_defense_mounts(Shape::Battleship) {
                mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 92.0);
            }
            // Its three turrets are `Shape::NavalTurret`s of their own, which turn to aim. The
            // middle one stands on a barbette, to fire over the front one.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.109], [-0.16, -0.11], [0.085, 0.085], 8);
        }
        Shape::Battlecruiser => {
            // Long and narrow. Its two laser turrets, one on the forecastle and one on the
            // quarterdeck, are `Shape::LaserTurret`s of their own, which turn to aim.
            mesh.hull(&side(&[[0.077, -0.5]], [0.087, 0.14], [0.07, 0.384], 2), 0.0);
            // A great tower raked back, as wide as the hull: low at the stern, high at the bow.
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [Vec3::new(-0.082, -0.24, -0.2), Vec3::new(0.082, -0.24, -0.2), Vec3::new(0.082, 0.08, -0.2), Vec3::new(-0.082, 0.08, -0.2)],
                [Vec3::new(-0.062, -0.19, -0.03), Vec3::new(0.062, -0.19, -0.03), Vec3::new(0.062, 0.05, 0.1), Vec3::new(-0.062, 0.05, 0.1)],
            );
            mesh.paint(Material::Trim);
            mesh.cuboid(
                [Vec3::new(-0.05, -0.05, 0.03), Vec3::new(0.05, -0.05, 0.03), Vec3::new(0.05, 0.03, 0.09), Vec3::new(-0.05, 0.03, 0.09)],
                [Vec3::new(-0.04, -0.04, 0.12), Vec3::new(0.04, -0.04, 0.12), Vec3::new(0.04, 0.02, 0.18), Vec3::new(-0.04, 0.02, 0.18)],
            );
            // Two raked funnels side by side, and a mast.
            for x in [-0.036_f32, 0.036] {
                mesh.paint(Material::Hull);
                mesh.beam([x, -0.2, -0.1], [x, -0.27, 0.1], 0.024, 0.032);
                mesh.paint(Material::Metal);
                mesh.beam([x, -0.266, 0.09], [x, -0.272, 0.11], 0.02, 0.027);
            }
            mesh.frustum([0.0, -0.02], [0.16, 0.44], [0.014, 0.008], 6);
            // Its tactical missile defense: one of the fleet's mount, on a platform behind the bridge.
            mesh.paint(Material::Hull);
            mesh.block([-0.035, -0.15, -0.03], [0.035, -0.07, 0.03]);
            for foot in missile_defense_mounts(Shape::Battlecruiser) {
                mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 86.0);
            }
            // Its torpedoes: a pair of tubes under a hood on a sponson out from each side
            // amidships. Wide at the waist, where a destroyer is lean from end to end.
            for x in [-0.105_f32, 0.105] {
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.035, -0.1, -0.3], [x + 0.035, 0.06, -0.17], 0.02);
                mesh.paint(Material::Trim);
                mesh.bevel([x - 0.03, -0.08, -0.17], [x + 0.03, -0.01, -0.135], 0.01);
                mesh.paint(Material::Metal);
                for tube in [-0.014_f32, 0.014] {
                    mesh.beam([x + tube, -0.02, -0.152], [x + tube, 0.07, -0.152], 0.01, 0.01);
                }
            }
            // The barbettes its turrets stand on.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 27.0 / 86.0], [-0.16, -0.15], [0.085, 0.085], 8);
            mesh.frustum([0.0, -31.0 / 86.0], [-0.2, -0.19], [0.085, 0.085], 8);
        }
        Shape::Submarine => {
            let outline = [[-0.03, -0.5], [0.03, -0.5], [0.08, -0.38], [0.09, 0.24], [0.045, 0.44], [-0.045, 0.44], [-0.09, 0.24], [-0.08, -0.38]];
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.5, -0.32], [0.55, 1.0]);
            mesh.prism(&outline, [-0.32, -0.25], [1.0, 0.7]);
            // A swept, slab-sided sail: its leading edge raked back.
            mesh.paint(Material::Trim);
            mesh.cuboid(
                [Vec3::new(-0.035, 0.02, -0.27), Vec3::new(0.035, 0.02, -0.27), Vec3::new(0.035, 0.2, -0.27), Vec3::new(-0.035, 0.2, -0.27)],
                [Vec3::new(-0.025, 0.02, -0.08), Vec3::new(0.025, 0.02, -0.08), Vec3::new(0.025, 0.11, -0.08), Vec3::new(-0.025, 0.11, -0.08)],
            );
            // The team's stripe down the deck.
            mesh.block([-0.03, -0.36, -0.255], [0.03, 0.36, -0.245]);
            mesh.paint(Material::Hull);
            mesh.block([-0.1, 0.1, -0.13], [0.1, 0.14, -0.115]);
            // Broad diving planes at the bow and the stern: a hunter, slim between its fins,
            // where the missile submarine is a long broad deck.
            mesh.block([-0.18, 0.3, -0.34], [0.18, 0.37, -0.325]);
            mesh.block([-0.15, -0.47, -0.38], [0.15, -0.4, -0.365]);
            mesh.block([-0.008, -0.47, -0.33], [0.008, -0.39, -0.21]);
            // The deck gun, forward of the sail, is a `Shape::DeckGun` of its own, which turns to
            // aim. Its torpedo tubes, out of the bow either side of the stem.
            mesh.paint(Material::Metal);
            for x in [-0.028_f32, 0.028] {
                mesh.body(
                    x,
                    &[[0.38, 0.016, 0.016, -0.31], [0.47, 0.016, 0.016, -0.31]],
                    6,
                );
                mesh.launcher_mouth([x, 0.47, -0.31], 0.016);
            }
        }
        Shape::MissileSubmarine => {
            let outline = [[-0.03, -0.5], [0.03, -0.5], [0.076, -0.38], [0.084, 0.28], [0.042, 0.46], [-0.042, 0.46], [-0.084, 0.28], [-0.076, -0.38]];
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.5, -0.3], [0.55, 1.0]);
            mesh.prism(&outline, [-0.3, -0.23], [1.0, 0.75]);
            // A broad missile deck behind the tower, wider than the hull under it, with the
            // team's stripe down each edge.
            let deck = [[-0.13, -0.42], [0.13, -0.42], [0.13, 0.06], [0.09, 0.15], [-0.09, 0.15], [-0.13, 0.06]];
            mesh.prism(&deck, [-0.34, -0.2], [0.85, 1.0]);
            mesh.paint(Material::Trim);
            mesh.cuboid(
                [Vec3::new(-0.036, 0.16, -0.25), Vec3::new(0.036, 0.16, -0.25), Vec3::new(0.036, 0.36, -0.25), Vec3::new(-0.036, 0.36, -0.25)],
                [Vec3::new(-0.026, 0.16, -0.04), Vec3::new(0.026, 0.16, -0.04), Vec3::new(0.026, 0.27, -0.04), Vec3::new(-0.026, 0.27, -0.04)],
            );
            for x in [-0.108_f32, 0.108] {
                mesh.block([x - 0.018, -0.4, -0.2], [x + 0.018, 0.05, -0.192]);
            }
            mesh.paint(Material::Hull);
            mesh.block([-0.095, 0.24, -0.09], [0.095, 0.28, -0.075]);
            mesh.block([-0.008, -0.47, -0.3], [0.008, -0.4, -0.17]);
            // Its nuclear missiles: three great hatches down the middle of the deck, one for each
            // it can keep. Its cruise missiles: two rows of small hatches forward of them.
            for y in [-0.35_f32, -0.23, -0.11] {
                mesh.paint(Material::Metal);
                mesh.block([-0.075, y - 0.05, -0.2], [0.075, y + 0.05, -0.192]);
                mesh.paint(Material::Glow);
                mesh.block([-0.055, y - 0.036, -0.192], [0.055, y + 0.036, -0.186]);
                mesh.launcher_mouth([0.0, y, -0.186], 0.05);
            }
            mesh.paint(Material::Glow);
            mesh.weapon = 1;
            for y in [-0.025_f32, 0.035] {
                for x in [-0.045_f32, 0.045] {
                    mesh.block([x - 0.024, y - 0.022, -0.2], [x + 0.024, y + 0.022, -0.19]);
                    mesh.launcher_mouth([x, y, -0.19], 0.024);
                }
            }
        }
        Shape::EscortCorvette => {
            // A slim hull with a broad, angular sponson either side under a team-colored cross
            // deck, flared out from the waterline: wide for a small ship, with hard edges where
            // the Survey Directorate's ships have outrigger hulls.
            mesh.hull(&side(&[[0.087, -0.5]], [0.087, 0.133], [0.06, 0.383], 2), 0.08);
            mesh.paint(Material::Hull);
            for sign in [-1.0_f32, 1.0] {
                let sponson = [[0.06, -0.4], [0.2, -0.36], [0.253, -0.26], [0.253, 0.12], [0.18, 0.233], [0.06, 0.233]].map(|[x, y]| [x * sign, y]);
                let sponson: Vec<[f32; 2]> = if sign < 0.0 { sponson.iter().rev().copied().collect() } else { sponson.to_vec() };
                mesh.prism(&sponson, [-0.34, -0.24], [0.55, 1.0]);
            }
            // Just under the deck, so that the deck covers it inside the middle hull.
            mesh.paint(Material::Trim);
            mesh.block([-0.24, -0.3, -0.25], [0.24, 0.033, -0.205]);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.065, -0.25, -0.2], [0.065, 0.12, 0.0], 0.03);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.05, 0.03, 0.0], [0.05, 0.11, 0.08], 0.02);
            // The shield emitter on a tall mast, over the cross deck.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.133], [0.0, 0.28], [0.03, 0.022], 8);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, -0.133], [0.28, 0.42], [0.13, 0.13], 12);
            mesh.frustum([0.0, -0.133], [0.42, 0.5], [0.1, 0.04], 12);
        }
        // One traveling bridge on two rails, parked toward the west end of the bay.
        Shape::FactoryT2 => {
            mesh.factory_floor();
            mesh.bay_walls_t2();
            for y in [-0.39_f32, 0.39] {
                mesh.paint(Material::Metal);
                mesh.block([-0.43, y - 0.032, 0.05], [0.43, y + 0.032, 0.10]);
            }
            // The bridge crane runs the length of its rails and back while the factory builds.
            let run = [FACTORY_T2_CRANE_RUN, 0.0, 0.0];
            mesh.moving(motion::SLIDE, run, |mesh| {
                for y in [-0.39_f32, 0.39] {
                    mesh.paint(Material::Trim);
                    mesh.bevel([-0.33, y - 0.059, 0.10], [-0.07, y + 0.059, 0.22], 0.032);
                    mesh.paint(Material::Hull);
                    mesh.beam([-0.29, y, 0.20], [-0.22, y, 0.37], 0.038, 0.035);
                    mesh.beam([-0.11, y, 0.20], [-0.18, y, 0.37], 0.038, 0.035);
                }
                mesh.paint(Material::Trim);
                mesh.bevel([-0.27, -0.46, 0.35], [-0.13, 0.46, 0.47], 0.027);
                mesh.paint(Material::Metal);
                mesh.block([-0.23, -0.43, 0.31], [-0.17, 0.43, 0.35]);
                mesh.paint(Material::Hull);
                mesh.bevel([-0.30, 0.065, 0.21], [-0.10, 0.24, 0.34], 0.028);
            });
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE | motion::SLIDE, run, |mesh| mesh.block([-0.23, 0.12, 0.16], [-0.17, 0.18, 0.21]));
            // Two smokestacks on the north wall.
            mesh.paint(Material::Metal);
            for x in [-0.38_f32, 0.38] {
                mesh.frustum([x, 0.42], [0.05, 0.48], [0.055, 0.045], 6);
            }
        }
        // The headquarters yard builds in the open. Either ramp can be the exit.
        Shape::FactoryT3 => {
            mesh.factory_floor();
            mesh.bay_walls_t3();

            // A darker assembly bed leaves a pale concrete apron at each end. A broken
            // center stripe and two worn wheel paths read in both rollout directions.
            mesh.paint(Material::Panel);
            mesh.block([-0.35, -0.29, -0.44], [0.35, 0.29, -0.436]);
            mesh.paint(Material::Metal);
            for y in [-0.17_f32, 0.17] {
                mesh.block([-0.41, y - 0.035, -0.44], [0.41, y + 0.035, -0.432]);
            }
            mesh.paint(Material::Hull);
            for x in [-0.27_f32, -0.13, 0.02, 0.19] {
                mesh.block([x, -0.016, -0.436], [x + 0.09, 0.016, -0.43]);
            }

            // Longitudinal crane rails sit on the walls. The two hoists face inward,
            // leaving the center visible from above even with a vehicle on the bed.
            for side in [-1.0_f32, 1.0] {
                let y = side * 0.38;
                mesh.paint(Material::Metal);
                for x in [-0.29_f32, 0.29] {
                    mesh.bevel([x - 0.052, y - 0.042, 0.1], [x + 0.052, y + 0.042, 0.37], 0.015);
                }
                mesh.beam([-0.29, y, 0.12], [0.0, y, 0.35], 0.021, 0.022);
                mesh.beam([0.0, y, 0.35], [0.29, y, 0.12], 0.021, 0.022);
                mesh.paint(Material::Trim);
                mesh.bevel([-0.38, y - 0.063, 0.34], [0.38, y + 0.063, 0.49], 0.032);

                // Each hoist runs along its rail over the bed and back while the factory builds,
                // the two passing each other.
                let x = side * 0.13;
                let tip = side * 0.225;
                let run = [-side * FACTORY_T3_HOIST_RUN, 0.0, 0.0];
                mesh.moving(motion::SLIDE, run, |mesh| {
                    mesh.paint(Material::Hull);
                    mesh.bevel([x - 0.074, tip.min(y) - 0.035, 0.35], [x + 0.074, tip.max(y) + 0.035, 0.45], 0.024);
                    mesh.paint(Material::Metal);
                    mesh.block([x - 0.036, tip - 0.027, 0.15], [x + 0.036, tip + 0.027, 0.35]);
                });
                mesh.paint(Material::Glow);
                mesh.moving(motion::PULSE | motion::SLIDE, run, |mesh| {
                    mesh.block([x - 0.036, tip - 0.027, 0.12], [x + 0.036, tip + 0.027, 0.15]);
                });
            }
        }
        // An open deck with a lit round pad, where aircraft are built and lift off, a hangar
        // behind it, and a control tower.
        Shape::AirFactory => {
            mesh.air_deck();

            // A hangar along the north edge, open towards the pad.
            mesh.paint(Material::Trim);
            mesh.arch(0.0, 0.42, [0.36, 0.5], -0.44, 0.42, 10);
            // A control tower in the south-east corner.
            mesh.paint(Material::Hull);
            mesh.frustum([0.41, -0.41], [-0.44, 0.12], [0.06, 0.05], 6);
            mesh.paint(Material::Glow);
            mesh.frustum([0.41, -0.41], [0.12, 0.22], [0.085, 0.075], 6);
            mesh.paint(Material::Metal);
            mesh.frustum([0.41, -0.41], [0.22, 0.32], [0.012, 0.01], 4);
        }
        // The T2 deck: a larger hangar, and two towers joined by approach lights.
        Shape::AirFactoryT2 => {
            mesh.air_deck();

            // A larger hangar, with a lit sign over its door, and a wing down the west side.
            mesh.deck_wing(-1.0, [-0.3, 0.32], 0.3);
            mesh.paint(Material::Trim);
            mesh.arch(0.0, 0.44, [0.34, 0.5], -0.44, 0.5, 12);
            mesh.paint(Material::Glow);
            mesh.block([-0.22, 0.33, -0.12], [0.22, 0.34, -0.09]);
            mesh.paint(Material::Metal);
            mesh.bevel([-0.25, 0.325, -0.44], [0.25, 0.345, -0.13], 0.02);
            // Control towers in both southern corners, joined by a gantry of approach lights.
            for x in [-0.41_f32, 0.41] {
                mesh.paint(Material::Hull);
                mesh.frustum([x, -0.41], [-0.44, 0.2], [0.06, 0.05], 6);
                mesh.paint(Material::Glass);
                mesh.frustum([x, -0.41], [0.2, 0.3], [0.075, 0.085], 6);
                mesh.paint(Material::Trim);
                mesh.frustum([x, -0.41], [0.3, 0.34], [0.09, 0.08], 6);
            }
            mesh.paint(Material::Metal);
            mesh.block([-0.41, -0.44, 0.12], [0.41, -0.38, 0.16]);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
                for x in [-0.24_f32, -0.08, 0.08, 0.24] {
                    mesh.block([x - 0.035, -0.435, 0.16], [x + 0.035, -0.385, 0.18]);
                }
            });
        }
        // The T3 deck: a great hangar of two bays, a tall tower with a turning dish, and fuel tanks.
        Shape::AirFactoryT3 => {
            mesh.air_deck();

            // A great hangar along the north edge, divided into two bays, and a wing down each side.
            mesh.deck_wing(-1.0, [-0.3, 0.28], 0.36);
            mesh.deck_wing(1.0, [-0.3, 0.28], 0.36);
            // Separate barrel roofs leave a visible valley between the two aircraft bays.
            for x in [-0.24_f32, 0.24] {
                mesh.paint(Material::Trim);
                mesh.arch(x, 0.24, [0.27, 0.5], -0.44, 0.54, 12);
                mesh.paint(Material::Metal);
                mesh.bevel([x - 0.15, 0.25, -0.44], [x + 0.15, 0.275, -0.12], 0.025);
                mesh.paint(Material::Glow);
                mesh.block([x - 0.13, 0.255, -0.1], [x + 0.13, 0.27, -0.075]);
            }
            // A tall tower with a turning radar dish, in the south-west corner.
            mesh.paint(Material::Hull);
            mesh.frustum([-0.41, -0.41], [-0.44, 0.28], [0.07, 0.05], 6);
            mesh.paint(Material::Glow);
            mesh.frustum([-0.41, -0.41], [0.28, 0.36], [0.09, 0.08], 6);
            mesh.paint(Material::Metal);
            mesh.frustum([-0.41, -0.41], [0.36, 0.42], [0.02, 0.015], 6);
            mesh.moving(motion::SPIN, [-0.41, -0.41, 0.0], |mesh| {
                mesh.cuboid(
                    [Vec3::new(-0.48, -0.43, 0.4), Vec3::new(-0.34, -0.43, 0.4), Vec3::new(-0.34, -0.4, 0.4), Vec3::new(-0.48, -0.4, 0.4)],
                    [Vec3::new(-0.48, -0.39, 0.5), Vec3::new(-0.34, -0.39, 0.5), Vec3::new(-0.34, -0.36, 0.5), Vec3::new(-0.48, -0.36, 0.5)],
                );
            });
            // Fuel tanks in the south-east corner.
            mesh.paint(Material::Hull);
            for x in [0.3_f32, 0.42] {
                mesh.frustum([x, -0.42], [-0.44, -0.2], [0.05, 0.05], 8);
            }
        }
        Shape::GeneratorT2 => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.5, -0.36, -0.5], [0.5, 0.36, -0.3], 0.04);
            for x in [-0.25_f32, 0.25] {
                mesh.paint(Material::Hull);
                mesh.frustum([x, 0.0], [-0.3, 0.2], [0.24, 0.13], 10);
                mesh.paint(Material::Trim);
                mesh.frustum([x, 0.0], [0.2, 0.5], [0.13, 0.18], 10);
            }
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [-0.3, -0.05], [0.1, 0.07], 8);
        }
        Shape::GeneratorT3 => {
            // The dark, wide footing carries a tall reactor with four braced cooling towers.
            mesh.paint(Material::Metal);
            mesh.bevel([-0.49, -0.49, -0.5], [0.49, 0.49, -0.38], 0.09);
            mesh.bevel([-0.29, -0.29, -0.38], [0.29, 0.29, -0.23], 0.05);
            for x in [-0.33_f32, 0.33] {
                for y in [-0.33_f32, 0.33] {
                    mesh.paint(Material::Hull);
                    mesh.frustum([x, y], [-0.38, -0.07], [0.13, 0.085], 6);
                    mesh.paint(Material::Metal);
                    mesh.frustum([x, y], [-0.07, 0.12], [0.085, 0.068], 6);
                    mesh.paint(Material::Glow);
                    mesh.frustum([x, y], [0.12, 0.15], [0.052, 0.045], 6);
                }
            }

            // Paired vertical light slots on each face identify the core from any approach.
            mesh.paint(Material::Metal);
            mesh.bevel([-0.215, -0.215, -0.29], [0.215, 0.215, 0.30], 0.04);
            mesh.paint(Material::Glow);
            for side in [-0.215_f32, 0.215] {
                for center in [-0.085_f32, 0.085] {
                    let low = center - 0.035;
                    let high = center + 0.035;
                    mesh.block([low, side - 0.012, -0.20], [high, side + 0.012, 0.25]);
                    mesh.block([side - 0.012, low, -0.20], [side + 0.012, high, 0.25]);
                }
            }

            // Team color on the armored crown, with a small lit vent visible from overhead.
            mesh.paint(Material::Trim);
            mesh.bevel([-0.29, -0.29, 0.24], [0.29, 0.29, 0.39], 0.07);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [0.39, 0.47], [0.17, 0.13], 8);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [0.47, 0.5], [0.085, 0.075], 8);
        }
        Shape::ExtractorT2 => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.32], [0.5, 0.45], 6);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.32, -0.24], [0.45, 0.4], 6);
            // Three exposed rams feed one wellhead. Their shoes follow the hexagonal footing.
            for index in 0..3 {
                let angle = index as f32 * std::f32::consts::TAU / 3.0;
                let (sin, cos) = angle.sin_cos();
                let at = [cos * 0.285, sin * 0.285];
                mesh.paint(Material::Trim);
                mesh.frustum(at, [-0.24, 0.02], [0.12, 0.11], 8);
                mesh.paint(Material::Metal);
                mesh.frustum(at, [0.02, 0.21], [0.058, 0.058], 8);
                mesh.paint(Material::Hull);
                mesh.frustum(at, [0.21, 0.28], [0.104, 0.095], 8);
                mesh.beam([at[0], at[1], 0.245], [cos * 0.07, sin * 0.07, 0.12], 0.037, 0.033);
            }
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.24, 0.17], [0.13, 0.1], 8);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [0.17, 0.22], [0.1, 0.08], 8);
        }
        Shape::ExtractorT3 => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.48, -0.43, -0.5], [0.48, 0.43, -0.35], 0.11);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.44, -0.39, -0.35], [0.44, 0.39, -0.29], 0.09);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.29, -0.19], [0.22, 0.2], 12);
            mesh.frustum([0.0, 0.0], [-0.19, 0.34], [0.07, 0.07], 8);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [-0.19, -0.13], [0.16, 0.14], 12);
            // Raked legs leave the drill string visible through the frame.
            for side in [-1.0_f32, 1.0] {
                mesh.paint(Material::Metal);
                mesh.beam([side * 0.22, -0.18, 0.08], [side * 0.22, 0.18, 0.08], 0.025, 0.025);
                for end in [-1.0_f32, 1.0] {
                    mesh.paint(Material::Hull);
                    mesh.beam([side * 0.32, end * 0.26, -0.29], [side * 0.15, end * 0.11, 0.35], 0.048, 0.048);
                    mesh.paint(Material::Metal);
                    mesh.beam([side * 0.31, end * 0.25, -0.26], [side * 0.22, 0.0, 0.08], 0.022, 0.022);
                }
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.22, -0.16, 0.32], [0.22, 0.16, 0.41], 0.035);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.21, -0.145, 0.41], [0.21, 0.145, 0.48], 0.035);
            mesh.paint(Material::Glow);
            mesh.block([-0.13, -0.035, 0.48], [0.13, 0.035, 0.49]);
        }
        // A quayside jib leaves the ship visible alongside the covered workshop.
        Shape::NavalFactoryT2 => {
            mesh.piers();
            mesh.slip_roof(-1.0, 0.36, 0.2);
            mesh.paint(Material::Hull);
            mesh.frustum([0.32, -0.4], [-0.32, 0.06], [0.095, 0.07], 8);
            mesh.paint(Material::Trim);
            mesh.bevel([0.22, -0.49, 0.06], [0.42, -0.28, 0.19], 0.025);
            mesh.beam([0.32, -0.32, 0.13], [0.12, 0.13, 0.37], 0.04, 0.034);
            mesh.paint(Material::Metal);
            mesh.beam([0.32, -0.43, 0.17], [0.32, -0.37, 0.35], 0.021, 0.021);
            mesh.beam([0.32, -0.37, 0.35], [0.12, 0.13, 0.37], 0.013, 0.013);
            mesh.block([0.11, 0.12, 0.16], [0.13, 0.14, 0.37]);
            mesh.paint(Material::Trim);
            mesh.bevel([0.075, 0.09, 0.12], [0.165, 0.17, 0.17], 0.01);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([0.10, 0.12, 0.11], [0.14, 0.14, 0.12]));
        }
        // Paired truss girders carry a transfer trolley across the T3 slip.
        Shape::NavalFactoryT3 => {
            mesh.piers();
            mesh.slip_roof(-1.0, 0.25, 0.22);
            mesh.slip_roof(1.0, 0.25, 0.22);
            for x in [-0.14_f32, 0.14] {
                mesh.paint(Material::Metal);
                for y in [-0.41_f32, 0.41] {
                    mesh.bevel([x - 0.045, y - 0.045, -0.32], [x + 0.045, y + 0.045, 0.24], 0.012);
                }
                mesh.block([x - 0.035, -0.45, 0.22], [x + 0.035, 0.45, 0.26]);
                mesh.paint(Material::Trim);
                mesh.block([x - 0.04, -0.45, 0.38], [x + 0.04, 0.45, 0.42]);
                for y in [-0.42_f32, -0.14, 0.14] {
                    mesh.beam([x, y, 0.39], [x, y + 0.14, 0.24], 0.018, 0.018);
                    mesh.beam([x, y + 0.14, 0.24], [x, y + 0.28, 0.39], 0.018, 0.018);
                }
            }
            // Park the trolley toward the pier, clear of the hull taking shape below.
            mesh.paint(Material::Hull);
            mesh.bevel([-0.19, 0.13, 0.41], [0.19, 0.31, 0.47], 0.02);
            mesh.bevel([-0.085, 0.14, 0.24], [0.085, 0.29, 0.42], 0.018);
            mesh.paint(Material::Glass);
            mesh.block([-0.07, 0.134, 0.29], [0.07, 0.145, 0.365]);
            mesh.lit_seawalls();
            // A control tower on the north pier, by the gantry.
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.44], [-0.32, 0.44], [0.055, 0.045], 6);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.44], [0.44, 0.5], [0.06, 0.055], 6);
        }
        // A single service bench along the north side leaves the work visible from the south.
        Shape::FactoryT2Support => {
            mesh.factory_floor();
            mesh.paint(Material::Hull);
            mesh.bevel([-0.45, 0.25, -0.44], [0.45, 0.49, -0.02], 0.045);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.44, 0.24, -0.025], [0.44, 0.485, 0.05], 0.025);
            // An inset tool chest faces the workpiece between the two arm pivots.
            mesh.paint(Material::Panel);
            mesh.block([-0.14, 0.24, -0.34], [0.14, 0.257, -0.10]);
            for side in [-1.0_f32, 1.0] {
                mesh.service_arm([side * 0.26, 0.36, 0.05], [-side * 0.13, -0.41]);
            }
            mesh.paint(Material::Metal);
            mesh.bevel([-0.40, -0.47, -0.44], [0.40, -0.36, -0.35], 0.024);
            mesh.paint(Material::Trim);
            for x in [-0.27_f32, 0.27] {
                mesh.bevel([x - 0.105, -0.48, -0.40], [x + 0.105, -0.35, -0.32], 0.018);
            }
        }
        // Four tool stations work in opposing pairs. Gaps between them break up the outer
        // silhouette and keep both the central workpiece and the two rollout ramps visible.
        Shape::FactoryT3Support => {
            mesh.factory_floor();
            for x in [-0.28_f32, 0.28] {
                for side in [-1.0_f32, 1.0] {
                    let y = side * 0.35;
                    mesh.paint(Material::Panel);
                    mesh.bevel([x - 0.17, y - 0.145, -0.44], [x + 0.17, y + 0.145, -0.30], 0.04);
                    mesh.paint(Material::Hull);
                    mesh.bevel([x - 0.15, y - 0.13, -0.30], [x + 0.15, y + 0.13, 0.04], 0.05);
                    mesh.paint(Material::Trim);
                    mesh.bevel([x - 0.145, y - 0.125, 0.035], [x + 0.145, y + 0.125, 0.12], 0.027);
                    mesh.service_arm([x, y, 0.12], [-x * 0.44, -side * 0.275]);
                }
            }
        }
        // A low flight-line bench. Both tools and the pressure receivers are on the west edge.
        Shape::AirFactoryT2Support => {
            mesh.air_deck();
            mesh.service_wall(-1.0);
            for y in [-0.29_f32, 0.29] {
                mesh.service_arm([-0.42, y, -0.27], [0.32, -y * 0.42]);
            }
            for y in [-0.09_f32, 0.09] {
                mesh.paint(Material::Hull);
                mesh.frustum([-0.40, y], [-0.27, -0.02], [0.084, 0.084], 10);
                mesh.paint(Material::Trim);
                mesh.frustum([-0.40, y], [-0.02, 0.04], [0.084, 0.054], 10);
            }
            // A broken guide stripe marks the open approach opposite the bench.
            mesh.paint(Material::Trim);
            for y in [-0.28_f32, 0.0, 0.28] {
                mesh.block([0.355, y - 0.11, -0.44], [0.475, y + 0.11, -0.432]);
            }
        }
        // Four independent tool stations leave the sides of the central lift pad open.
        Shape::AirFactoryT3Support => {
            mesh.air_deck();
            for side in [-1.0_f32, 1.0] {
                for end in [-1.0_f32, 1.0] {
                    let at = [side * 0.36, end * 0.32];
                    mesh.paint(Material::Hull);
                    mesh.frustum(at, [-0.44, -0.22], [0.14, 0.12], 10);
                    mesh.paint(Material::Trim);
                    mesh.frustum(at, [-0.22, -0.14], [0.125, 0.115], 10);
                    mesh.service_arm([at[0], at[1], -0.14], [-side * 0.19, -end * 0.15]);
                }
            }
            // Glazing on the booth faces the aircraft; its roof reads from the overhead camera.
            mesh.service_block([0.40, 0.5]);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.16, 0.35, -0.27], [0.16, 0.495, 0.02], 0.025);
            mesh.paint(Material::Glass);
            mesh.block([-0.13, 0.344, -0.09], [0.13, 0.355, -0.015]);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.18, 0.32, 0.015], [0.18, 0.498, 0.075], 0.021);
        }
        // An outfitting shed beside the slip. The south pier stays low and open.
        Shape::NavalFactoryT2Support => {
            mesh.piers();
            mesh.service_deck(0.34);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.45, 0.28, -0.32], [0.02, 0.49, -0.06], 0.035);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.46, 0.27, -0.07], [0.03, 0.495, 0.0], 0.022);
            mesh.paint(Material::Panel);
            for x in [-0.33_f32, -0.13] {
                mesh.block([x - 0.075, 0.273, -0.27], [x + 0.075, 0.286, -0.11]);
            }
            mesh.finger_pier(-0.26, -1.0, [0.2, 0.16]);
            mesh.finger_pier(0.26, 1.0, [-0.2, -0.16]);
        }
        // Tall lifting towers face one another across the ship. The four corner tools reach in below them.
        Shape::NavalFactoryT3Support => {
            mesh.piers();
            mesh.lit_seawalls();
            for side in [-1.0_f32, 1.0] {
                let y = side * 0.37;
                mesh.service_deck(if side < 0.0 { -0.42 } else { 0.34 });
                mesh.paint(Material::Panel);
                mesh.bevel([-0.20, y - 0.126, -0.32], [0.20, y + 0.126, -0.16], 0.033);
                mesh.paint(Material::Hull);
                for x in [-0.12_f32, 0.12] {
                    mesh.beam([x, y, -0.16], [x * 0.61, y - side * 0.04, 0.25], 0.050, 0.045);
                }
                mesh.paint(Material::Trim);
                mesh.bevel([-0.155, y - 0.095, 0.22], [0.155, y + 0.095, 0.35], 0.038);
                // The lifting head projects over the water beside the ship.
                mesh.paint(Material::Metal);
                mesh.beam([0.0, y, 0.28], [0.0, side * 0.19, 0.24], 0.044, 0.042);
                mesh.block([-0.031, side * 0.19 - 0.03, 0.015], [0.031, side * 0.19 + 0.03, 0.24]);
            }
            for x in [-0.28_f32, 0.28] {
                for side in [-1.0_f32, 1.0] {
                    mesh.finger_pier(x, side, [-x * 0.55, -side * 0.14]);
                }
            }
        }
        Shape::TorpedoLauncher => mesh.torpedo_turret(0.3, 0.06, &[0.0]),
        // Two pods of tubes either side of a cupola with a sonar mast.
        Shape::TorpedoLauncherT2 => {
            mesh.torpedo_turret(0.4, 0.06, &[-0.2, 0.2]);
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, -0.12], [0.06, 0.22], [0.1, 0.08], 8);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.12], [0.22, 0.44], [0.022, 0.016], 6);
            mesh.paint(Material::Glow);
            mesh.block([-0.035, -0.155, 0.42], [0.035, -0.085, 0.47]);
        }
        Shape::EngineerT2 => mesh.engineer_arms(2),
        Shape::EngineerT3 => mesh.engineer_arms(3),
        Shape::TransportT2 => {
            mesh.body(0.0, &[[-0.48, 0.07, 0.06, 0.02], [-0.32, 0.12, 0.11, 0.02], [0.26, 0.12, 0.11, 0.02], [0.4, 0.09, 0.08, 0.0], [0.49, 0.035, 0.035, -0.02]], 8);
            mesh.paint(Material::Glass);
            mesh.body(0.0, &[[0.32, 0.05, 0.03, 0.1], [0.41, 0.07, 0.045, 0.08], [0.47, 0.025, 0.02, 0.04]], 6);
            mesh.paint(Material::Panel);
            mesh.block([-0.08, -0.49, -0.07], [0.08, -0.44, 0.06]);
            mesh.paint(Material::Hull);
            for y in [-0.27_f32, 0.2] {
                mesh.wings(0.1, 0.22, [y - 0.06, y + 0.06], [y - 0.05, y + 0.04], [0.02, 0.012], 0.05);
            }
            mesh.fin(0.0, [-0.48, -0.36], 0.1, [-0.48, -0.42], 0.26, 0.015);
            for x in [-0.34_f32, 0.34] {
                for y in [-0.27_f32, 0.2] {
                    mesh.ducted_rotor([x, y], 0.13, true);
                }
            }
            mesh.paint(Material::Glow);
            mesh.block([-0.05, 0.44, 0.04], [0.05, 0.46, 0.07]);
        }
        Shape::TransportT3 => {
            // A wide, flat-topped cargo body, a cockpit at its nose, and a ramp at its tail.
            mesh.paint(Material::Hull);
            mesh.bevel([-0.17, -0.46, -0.1], [0.17, 0.3, 0.1], 0.05);
            mesh.cuboid(
                [Vec3::new(-0.17, 0.3, -0.1), Vec3::new(0.17, 0.3, -0.1), Vec3::new(0.1, 0.48, -0.06), Vec3::new(-0.1, 0.48, -0.06)],
                [Vec3::new(-0.17, 0.3, 0.05), Vec3::new(0.17, 0.3, 0.05), Vec3::new(0.1, 0.48, 0.0), Vec3::new(-0.1, 0.48, 0.0)],
            );
            mesh.paint(Material::Glass);
            mesh.block([-0.09, 0.38, 0.02], [0.09, 0.44, 0.05]);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.12, -0.42, 0.1], [0.12, 0.26, 0.13], 0.02);
            mesh.paint(Material::Panel);
            mesh.block([-0.12, -0.5, -0.08], [0.12, -0.46, 0.06]);
            // A spar either side, carrying three rotors.
            mesh.paint(Material::Hull);
            for y in [-0.3_f32, 0.0, 0.3] {
                mesh.wings(0.17, 0.26, [y - 0.04, y + 0.04], [y - 0.04, y + 0.04], [0.02, 0.02], 0.04);
            }
            mesh.paint(Material::Metal);
            for x in [-0.36_f32, 0.36] {
                mesh.block([x - 0.025, -0.42, 0.02], [x + 0.025, 0.42, 0.06]);
                for y in [-0.3_f32, 0.0, 0.3] {
                    mesh.ducted_rotor([x, y], 0.12, false);
                }
            }
            mesh.paint(Material::Glow);
            mesh.block([-0.05, 0.47, -0.04], [0.05, 0.49, -0.01]);
            // Its guns at the ground, a `Shape::ChinTurret` under its nose, and its guns against
            // aircraft, a `Shape::DorsalTurret` on its back behind the cockpit, are drawn on their
            // own, and turn to aim.
            // Its shield: an emitter on a short mast on its back, aft.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.22], [0.13, 0.19], [0.025, 0.02], 6);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, -0.22], [0.19, 0.24], [0.075, 0.075], 8);
            mesh.frustum([0.0, -0.22], [0.24, 0.27], [0.06, 0.025], 8);
        }
        Shape::SpyPlane => {
            mesh.body(0.0, &[[-0.5, 0.03, 0.02, 0.0], [-0.2, 0.06, 0.04, 0.0], [0.2, 0.05, 0.035, 0.0], [0.42, 0.025, 0.02, -0.005], [0.5, 0.004, 0.004, -0.01]], 8);
            mesh.paint(Material::Hull);
            mesh.wings(0.04, 0.3, [-0.42, 0.15], [-0.42, -0.3], [0.014, 0.006], 0.0);
            mesh.paint(Material::Metal);
            for x in [-0.15_f32, 0.15] {
                mesh.body(x, &[[-0.46, 0.035, 0.03, 0.01], [-0.1, 0.045, 0.04, 0.01], [0.12, 0.03, 0.03, 0.01]], 8);
            }
            mesh.paint(Material::Hull);
            for x in [-0.15_f32, 0.15] {
                mesh.fin(x, [-0.44, -0.3], 0.04, [-0.44, -0.38], 0.16, 0.008);
            }
            mesh.paint(Material::Glass);
            mesh.body(0.0, &[[0.24, 0.02, 0.012, 0.03], [0.32, 0.025, 0.018, 0.03], [0.38, 0.008, 0.006, 0.02]], 6);
        }
        // Slender where the commander is broad: a narrow body, collar, and backpack in team
        // colors, a small head, a mast and dish over its back, a thin tool arm on its left, and a
        // thin gun on its right.
        Shape::FieldRig => {
            mesh.frustum([0.0, 0.0], [-0.1, 0.22], [0.13, 0.17], 10);
            mesh.frustum([0.0, 0.0], [0.22, 0.27], [0.17, 0.12], 10);
            mesh.bevel([-0.08, -0.25, 0.0], [0.08, -0.14, 0.2], 0.03);
            mesh.paint(Material::Glow);
            mesh.block([-0.04, 0.155, 0.04], [0.04, 0.18, 0.14]);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.2], [0.2, 0.4], [0.018, 0.014], 6);
            mesh.frustum([0.0, -0.2], [0.38, 0.43], [0.08, 0.11], 10);
            mesh.paint(Material::Hull);
            mesh.ball([0.0, 0.03, 0.33], 0.065, 8, 4);
            for x in [-0.22_f32, 0.22] {
                mesh.ball([x, 0.0, 0.2], 0.05, 6, 3);
            }
            mesh.paint(Material::Glow);
            mesh.block([-0.045, 0.085, 0.32], [0.045, 0.1, 0.36]);
            // A tool arm on the left, reaching forward.
            mesh.paint(Material::Hull);
            mesh.beam([-0.22, 0.0, 0.18], [-0.26, 0.16, 0.06], 0.03, 0.03);
            mesh.paint(Material::Metal);
            mesh.beam([-0.26, 0.16, 0.06], [-0.22, 0.36, 0.1], 0.026, 0.026);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [-0.22, 0.38, 0.1], |mesh| mesh.frustum([-0.22, 0.38], [0.04, 0.14], [0.04, 0.024], 6));
            // The gun on the right.
            mesh.paint(Material::Hull);
            mesh.beam([0.22, 0.0, 0.18], [0.24, 0.08, 0.04], 0.035, 0.035);
            mesh.paint(Material::Metal);
            mesh.bevel([0.19, 0.0, -0.02], [0.29, 0.24, 0.08], 0.02);
            mesh.moving(motion::RECOIL, [0.24, 0.0, 0.03], |mesh| mesh.body(0.24, &[[0.22, 0.03, 0.03, 0.03], [0.5, 0.025, 0.025, 0.03]], 6));
            mesh.flash([0.24, 0.47, 0.03], 0.05);
        }
        Shape::FieldRigLegs => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.13, -0.08, -0.17], [0.13, 0.08, -0.08], 0.025);
            for x in [-0.11_f32, 0.11] {
                mesh.moving(motion::SWING, [x, 0.0, -0.12], |mesh| {
                    mesh.paint(Material::Hull);
                    mesh.beam([x, 0.0, -0.12], [x, -0.13, -0.28], 0.04, 0.038);
                    mesh.paint(Material::Metal);
                    mesh.beam([x, -0.13, -0.28], [x, 0.03, -0.45], 0.032, 0.032);
                    mesh.ball([x, -0.13, -0.28], 0.035, 6, 3);
                    mesh.paint(Material::Hull);
                    for (toe, spread) in [(-0.035_f32, -0.02_f32), (0.0, 0.0), (0.035, 0.02)] {
                        mesh.beam([x, 0.0, -0.47], [x + toe + spread, 0.15, -0.47], 0.018, 0.025);
                    }
                    mesh.beam([x, 0.02, -0.47], [x, -0.1, -0.47], 0.018, 0.025);
                });
            }
        }
        Shape::RadarT2 => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [-0.5, -0.4], [0.44, 0.38], 6);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.34, -0.32, -0.4], [-0.08, -0.06, -0.2], 0.02);
            mesh.bevel([0.08, 0.06, -0.4], [0.34, 0.32, -0.2], 0.02);
            mesh.paint(Material::Metal);
            for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                mesh.beam([x * 0.15, y * 0.15, -0.4], [x * 0.04, y * 0.04, 0.26], 0.014, 0.014);
            }
            for z in [-0.22_f32, -0.02, 0.16] {
                let half = 0.15 - (z + 0.4) / 0.66 * 0.11;
                mesh.block([-half, -half, z], [half, half, z + 0.02]);
            }
            // Two antennas crossing, which turn together.
            mesh.paint(Material::Trim);
            mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
                mesh.cuboid(
                    [Vec3::new(-0.4, -0.06, 0.26), Vec3::new(0.4, -0.06, 0.26), Vec3::new(0.4, 0.03, 0.26), Vec3::new(-0.4, 0.03, 0.26)],
                    [Vec3::new(-0.4, 0.05, 0.5), Vec3::new(0.4, 0.05, 0.5), Vec3::new(0.4, 0.14, 0.5), Vec3::new(-0.4, 0.14, 0.5)],
                );
                mesh.cuboid(
                    [Vec3::new(-0.06, -0.4, 0.26), Vec3::new(0.03, -0.4, 0.26), Vec3::new(0.03, 0.4, 0.26), Vec3::new(-0.06, 0.4, 0.26)],
                    [Vec3::new(0.05, -0.4, 0.5), Vec3::new(0.14, -0.4, 0.5), Vec3::new(0.14, 0.4, 0.5), Vec3::new(0.05, 0.4, 0.5)],
                );
            });
        }
        Shape::SonarT2 => {
            let float = [[-0.15, -0.27], [0.15, -0.27], [0.3, 0.0], [0.15, 0.27], [-0.15, 0.27], [-0.3, 0.0]];
            mesh.paint(Material::Hull);
            mesh.prism(&float, [-0.5, -0.3], [0.85, 1.0]);
            mesh.paint(Material::Trim);
            mesh.prism(&float, [-0.3, -0.26], [0.98, 0.9]);
            // Three outrigger pontoons on booms, each with a team-colored cap.
            for index in 0..3 {
                let angle = 0.52 + index as f32 / 3.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos() * 0.36, angle.sin() * 0.36);
                mesh.paint(Material::Metal);
                mesh.beam([angle.cos() * 0.2, angle.sin() * 0.2, -0.36], [x, y, -0.36], 0.025, 0.02);
                mesh.paint(Material::Hull);
                mesh.frustum([x, y], [-0.5, -0.32], [0.12, 0.1], 8);
                mesh.paint(Material::Trim);
                mesh.frustum([x, y], [-0.32, -0.29], [0.1, 0.09], 8);
            }
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.26, 0.36], [0.05, 0.035], 6);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
                for z in [-0.06_f32, 0.08, 0.22] {
                    mesh.frustum([0.0, 0.0], [z, z + 0.04], [0.15, 0.15], 10);
                }
            });
            mesh.paint(Material::Trim);
            mesh.ball([0.0, 0.0, 0.41], 0.08, 8, 4);
        }
        Shape::SonarT3 => {
            let float = [[-0.13, -0.32], [0.13, -0.32], [0.32, -0.13], [0.32, 0.13], [0.13, 0.32], [-0.13, 0.32], [-0.32, 0.13], [-0.32, -0.13]];
            mesh.paint(Material::Hull);
            mesh.prism(&float, [-0.5, -0.3], [0.85, 1.0]);
            mesh.paint(Material::Trim);
            mesh.prism(&float, [-0.3, -0.26], [0.98, 0.9]);
            // Four outrigger pontoons on booms, each with a team-colored cap.
            for index in 0..4 {
                let angle = std::f32::consts::FRAC_PI_4 + index as f32 / 4.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos() * 0.4, angle.sin() * 0.4);
                mesh.paint(Material::Metal);
                mesh.beam([angle.cos() * 0.24, angle.sin() * 0.24, -0.36], [x, y, -0.36], 0.025, 0.02);
                mesh.paint(Material::Hull);
                mesh.frustum([x, y], [-0.5, -0.32], [0.1, 0.085], 8);
                mesh.paint(Material::Trim);
                mesh.frustum([x, y], [-0.32, -0.29], [0.085, 0.075], 8);
            }
            // Hydrophone booms between the pontoons, leaning out over the water.
            mesh.paint(Material::Metal);
            for index in 0..4 {
                let angle = index as f32 / 4.0 * std::f32::consts::TAU;
                mesh.beam([angle.cos() * 0.26, angle.sin() * 0.26, -0.27], [angle.cos() * 0.44, angle.sin() * 0.44, -0.42], 0.015, 0.012);
            }
            // Twin masts, each with its stack of pulsing rings, either side of a central dome.
            for x in [-0.15_f32, 0.15] {
                mesh.paint(Material::Metal);
                mesh.frustum([x, 0.0], [-0.26, 0.3], [0.04, 0.03], 6);
                mesh.paint(Material::Glow);
                mesh.moving(motion::PULSE, [x, 0.0, 0.0], |mesh| {
                    for z in [-0.04_f32, 0.1] {
                        mesh.frustum([x, 0.0], [z, z + 0.035], [0.1, 0.1], 10);
                    }
                });
                mesh.paint(Material::Trim);
                mesh.ball([x, 0.0, 0.34], 0.055, 8, 4);
            }
            mesh.paint(Material::Hull);
            mesh.ball([0.0, 0.0, -0.22], 0.12, 10, 5);
        }
        Shape::PointDefenseT2 => {
            mesh.prism(&[[-0.26, -0.26], [0.26, -0.26], [0.3, -0.02], [0.2, 0.18], [-0.2, 0.18], [-0.3, -0.02]], [-0.05, 0.26], [1.0, 0.85]);
            // Armored cheeks either side.
            mesh.paint(Material::Hull);
            for x in [-0.3_f32, 0.3] {
                mesh.bevel([x - 0.045, -0.22, -0.04], [x + 0.045, 0.12, 0.2], 0.02);
            }
            mesh.paint(Material::Metal);
            for x in [-0.09_f32, 0.09] {
                mesh.moving(motion::RECOIL, [x, 0.12, 0.12], |mesh| mesh.body(x, &[[0.12, 0.042, 0.042, 0.12], [0.48, 0.035, 0.035, 0.12]], 6));
                mesh.flash([x, 0.47, 0.12], 0.05);
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.08, -0.2, 0.26], [0.08, 0.0, 0.38], 0.03);
            mesh.paint(Material::Glow);
            mesh.block([-0.06, 0.0, 0.3], [0.06, 0.012, 0.34]);
        }
        // On its emplacement's turntable: a sloped casemate between trunnion braces, an
        // ammunition hoist behind, and a very long barrel laid low (drawn longer still by
        // `UnitLook::gun_reach`, overhanging the emplacement): a thick breech jacket, a fume
        // extractor, recoil cylinders, and a muzzle brake, all kicking back. Modeled in the bottom
        // of its box, as the look draws it over twice its emplacement's height, so that its
        // barrel is drawn as long raised as it is laid.
        Shape::ArtilleryGunT3 => {
            mesh.cuboid(
                [Vec3::new(-0.24, -0.36, -0.44), Vec3::new(0.24, -0.36, -0.44), Vec3::new(0.24, 0.06, -0.44), Vec3::new(-0.24, 0.06, -0.44)],
                [Vec3::new(-0.17, -0.3, -0.272), Vec3::new(0.17, -0.3, -0.272), Vec3::new(0.17, -0.02, -0.272), Vec3::new(-0.17, -0.02, -0.272)],
            );
            mesh.paint(Material::Hull);
            for x in [-0.27_f32, 0.27] {
                mesh.bevel([x - 0.04, -0.16, -0.44], [x + 0.04, 0.04, -0.236], 0.015);
            }
            mesh.bevel([-0.1, -0.44, -0.44], [0.1, -0.36, -0.308], 0.015);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, -0.18, -0.32], |mesh| {
                mesh.beam([0.0, -0.18, -0.32], [0.0, 0.478, -0.226], 0.036, 0.028);
                mesh.beam([0.0, -0.18, -0.32], [0.0, 0.06, -0.286], 0.056, 0.044);
                mesh.beam([0.0, 0.22, -0.263], [0.0, 0.26, -0.257], 0.046, 0.036);
                mesh.beam([0.0, 0.418, -0.235], [0.0, 0.478, -0.226], 0.056, 0.044);
                for x in [-0.055_f32, 0.055] {
                    mesh.beam([x, -0.12, -0.29], [x, 0.14, -0.253], 0.016, 0.012);
                }
            });
            mesh.flash([0.0, 0.485, -0.225], 0.07);
        }
        Shape::ArtilleryEmplacement => {
            mesh.paint(Material::Hull);
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.46]);
            // Revetments round the edge, sloping in.
            let wall = |mesh: &mut MeshBuilder, bottom: [[f32; 2]; 4], top: [[f32; 2]; 4]| {
                mesh.cuboid(bottom.map(|[x, y]| Vec3::new(x, y, -0.46)), top.map(|[x, y]| Vec3::new(x, y, -0.36)));
            };
            for side in [-1.0_f32, 1.0] {
                let (outer, inner, top_outer, top_inner) = (0.5 * side, 0.4 * side, 0.47 * side, 0.42 * side);
                wall(&mut *mesh, [[-0.5, outer], [0.5, outer], [0.5, inner], [-0.5, inner]], [[-0.47, top_outer], [0.47, top_outer], [0.47, top_inner], [-0.47, top_inner]]);
                wall(&mut *mesh, [[outer, -0.4], [inner, -0.4], [inner, 0.4], [outer, 0.4]], [[top_outer, -0.4], [top_inner, -0.4], [top_inner, 0.4], [top_outer, 0.4]]);
            }
            // Bunkers at the corners, with team-colored roofs and a light each.
            for (x, y) in [(-0.39_f32, -0.39_f32), (0.39, -0.39), (-0.39, 0.39), (0.39, 0.39)] {
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.08, y - 0.08, -0.46], [x + 0.08, y + 0.08, -0.33], 0.02);
                mesh.paint(Material::Trim);
                mesh.block([x - 0.07, y - 0.07, -0.33], [x + 0.07, y + 0.07, -0.31]);
                mesh.paint(Material::Glow);
                mesh.block([x - x.signum() * 0.09, y - 0.015, -0.4], [x - x.signum() * 0.08, y + 0.015, -0.37]);
            }
            // The turntable, in team colors, and rails bringing shells to it from the back.
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.46, -0.41], [0.32, 0.31], 16);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.41, -0.4], [0.27, 0.27], 16);
            for x in [-0.05_f32, 0.05] {
                mesh.block([x - 0.012, -0.4, -0.46], [x + 0.012, -0.3, -0.445]);
            }
        }
        // An eight-sided base under a broader emitter than the T2's, ringed by eight secondary
        // emitters, one at each corner.
        Shape::ShieldGeneratorT3 => {
            let corner = |index: usize, radius: f32| {
                let angle = (index as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
                [radius * angle.cos(), radius * angle.sin()]
            };
            let eight: Vec<[f32; 2]> = (0..8).map(|index| corner(index, 0.5)).collect();
            mesh.paint(Material::Hull);
            mesh.prism(&eight, [-0.5, -0.34], [1.0, 0.92]);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.34, -0.28], [0.4, 0.37], 8);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.28, 0.14], [0.2, 0.15], 6);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [0.14, 0.3], [0.15, 0.37], 8);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [0.3, 0.46], [0.37, 0.12], 8);
            for index in 0..8 {
                let [x, y] = corner(index, 0.42);
                mesh.paint(Material::Hull);
                mesh.frustum([x, y], [-0.34, -0.06], [0.05, 0.04], 5);
                mesh.paint(Material::Glow);
                mesh.ball([x, y, -0.02], 0.055, 5, 3);
            }
        }
        Shape::FabricatorT3 => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.48, -0.48, -0.5], [0.48, 0.48, -0.4], 0.03);
            // Four cooling fins in an X.
            mesh.paint(Material::Metal);
            for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                mesh.beam([x * 0.16, y * 0.16, -0.12], [x * 0.42, y * 0.42, -0.12], 0.03, 0.28);
            }
            // The core in team colors, ringed with light, under a team-colored dome.
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [-0.4, 0.3], [0.26, 0.24], 12);
            mesh.paint(Material::Glow);
            for z in [-0.26_f32, 0.0, 0.24] {
                mesh.frustum([0.0, 0.0], [z, z + 0.06], [0.3, 0.3], 12);
            }
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [0.3, 0.45], [0.24, 0.1], 12);
        }
        // A half-track, long and narrow: wheels under fenders at the front, a hood and a cab, a
        // pedestal for the guns over the tracks, outriggers either side of it, and an ammunition
        // locker on the bed behind.
        Shape::FlakHull => {
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for (low, high) in [(-0.22_f32, -0.11_f32), (0.11, 0.22)] {
                mesh.bevel([low, -0.5, -0.5], [high, 0.12, -0.3], 0.04);
            }
            for x in [-0.165_f32, 0.165] {
                mesh.bevel([x - 0.05, 0.24, -0.5], [x + 0.05, 0.44, -0.32], 0.05);
            }
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for x in [-0.165_f32, 0.165] {
                mesh.block([x - 0.055, 0.22, -0.32], [x + 0.055, 0.46, -0.29]);
            }
            mesh.bevel([-0.13, -0.48, -0.46], [0.13, 0.2, -0.2], 0.03);
            // The hood, sloping down to the nose, and the cab behind it.
            mesh.cuboid(
                [Vec3::new(-0.11, 0.2, -0.46), Vec3::new(0.11, 0.2, -0.46), Vec3::new(0.11, 0.5, -0.46), Vec3::new(-0.11, 0.5, -0.46)],
                [Vec3::new(-0.11, 0.2, -0.2), Vec3::new(0.11, 0.2, -0.2), Vec3::new(0.11, 0.48, -0.3), Vec3::new(-0.11, 0.48, -0.3)],
            );
            mesh.bevel([-0.12, 0.16, -0.2], [0.12, 0.3, -0.1], 0.03);
            mesh.paint(Material::Glass);
            mesh.block([-0.09, 0.3, -0.17], [0.09, 0.31, -0.12]);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.2, -0.1], [0.12, 0.11], 8);
            // Outriggers either side at mid-length, each on a pad: with the hull, a cross from above.
            for x in [-1.0_f32, 1.0] {
                mesh.beam([x * 0.13, 0.0, -0.24], [x * 0.41, 0.0, -0.44], 0.035, 0.03);
                mesh.bevel([x * 0.41 - 0.06, -0.07, -0.5], [x * 0.41 + 0.06, 0.07, -0.44], 0.015);
            }
            mesh.paint(Material::Trim);
            mesh.bevel([-0.11, -0.46, -0.2], [0.11, -0.3, -0.14], 0.02);
        }
        Shape::Airfield => {
            mesh.paint(Material::Hull);
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.3]);
            mesh.paint(Material::Trim);
            for (x, y) in [(-0.25_f32, -0.25_f32), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                mesh.frustum([x, y], [-0.3, -0.24], [0.2, 0.2], 12);
            }
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.3, 0.4], [0.07, 0.05], 6);
            mesh.paint(Material::Glow);
            mesh.block([-0.1, -0.1, 0.4], [0.1, 0.1, 0.5]);
        }
        Shape::AntiAirGun => mesh.anti_air_gun([0.0, 0.0, -0.1], 1.0),
        Shape::RigYard => {
            mesh.paint(Material::Hull);
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.35]);
            mesh.paint(Material::Metal);
            for (x, y) in [(-0.38_f32, -0.38_f32), (0.38, -0.38), (-0.38, 0.38), (0.38, 0.38)] {
                mesh.frustum([x, y], [-0.35, 0.3], [0.09, 0.07], 6);
            }
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.frustum([0.0, 0.0], [-0.35, -0.05], [0.26, 0.18], 12));
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [0.3, 0.4], [0.48, 0.42], 16);
        }
        // Rings from the rim at the bottom of the box up to a point at the top, with no base,
        // so that it can be drawn over whatever it covers.
        Shape::Dome => {
            const SIDES: usize = 32;
            const RINGS: usize = 10;
            let at = |ring: usize, side: usize| {
                let up = ring as f32 / RINGS as f32 * std::f32::consts::FRAC_PI_2;
                let around = 0.1 + side as f32 / SIDES as f32 * std::f32::consts::TAU;
                Vec3::new(0.5 * up.cos() * around.cos(), 0.5 * up.cos() * around.sin(), -0.5 + up.sin())
            };
            let center = Vec3::new(0.0, 0.0, -0.5);
            for ring in 0..RINGS {
                for side in 0..SIDES {
                    let next = (side + 1) % SIDES;
                    if ring + 1 == RINGS {
                        mesh.face(&[at(ring, side), at(ring, next), Vec3::new(0.0, 0.0, 0.5)], center);
                    } else {
                        mesh.face(&[at(ring, side), at(ring, next), at(ring + 1, next), at(ring + 1, side)], center);
                    }
                }
            }
        }
        // Eight wheels under a long chassis, a cab in front, and a bed for the missile box.
        Shape::MissileTruck => {
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for x in [-0.165_f32, 0.165] {
                for y in [-0.38_f32, -0.22, -0.06, 0.36] {
                    mesh.bevel([x - 0.035, y - 0.06, -0.5], [x + 0.035, y + 0.06, -0.34], 0.02);
                }
            }
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for x in [-0.165_f32, 0.165] {
                mesh.block([x - 0.04, -0.45, -0.34], [x + 0.04, 0.01, -0.315]);
                mesh.block([x - 0.04, 0.29, -0.34], [x + 0.04, 0.43, -0.315]);
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.125, -0.5, -0.46], [0.125, 0.48, -0.32], 0.02);
            mesh.bevel([-0.14, -0.48, -0.32], [0.14, 0.27, -0.27], 0.02);
            mesh.bevel([-0.14, 0.29, -0.32], [0.14, 0.47, -0.12], 0.03);
            mesh.paint(Material::Glass);
            mesh.block([-0.11, 0.47, -0.23], [0.11, 0.485, -0.16]);
        }
        // Four wheels under a short, wide body, a cab in front, and team-colored fenders.
        Shape::ShieldCarrier => {
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for x in [-0.34_f32, 0.34] {
                for y in [-0.28_f32, 0.28] {
                    mesh.bevel([x - 0.06, y - 0.11, -0.5], [x + 0.06, y + 0.11, -0.28], 0.03);
                }
            }
            mesh.motion = 0;
            mesh.paint(Material::Trim);
            for x in [-0.34_f32, 0.34] {
                for y in [-0.28_f32, 0.28] {
                    mesh.block([x - 0.065, y - 0.13, -0.28], [x + 0.065, y + 0.13, -0.25]);
                }
            }
            mesh.paint(Material::Hull);
            mesh.bevel([-0.28, -0.46, -0.44], [0.28, 0.46, -0.22], 0.03);
            mesh.bevel([-0.24, 0.26, -0.22], [0.24, 0.45, -0.06], 0.03);
            mesh.paint(Material::Glass);
            mesh.block([-0.2, 0.45, -0.16], [0.2, 0.465, -0.09]);
        }
        // Narrow tracks under fenders, either side of a long body for the casemate.
        Shape::CasemateHull => {
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for (low, high) in [(-0.265_f32, -0.17_f32), (0.17, 0.265)] {
                mesh.bevel([low, -0.46, -0.5], [high, 0.2, -0.28], 0.04);
            }
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for (low, high) in [(-0.267_f32, -0.16_f32), (0.16, 0.267)] {
                mesh.block([low, -0.48, -0.28], [high, 0.22, -0.25]);
            }
            mesh.cuboid(
                [Vec3::new(-0.18, -0.44, -0.46), Vec3::new(0.18, -0.44, -0.46), Vec3::new(0.18, 0.24, -0.46), Vec3::new(-0.18, 0.24, -0.46)],
                [Vec3::new(-0.18, -0.44, -0.16), Vec3::new(0.18, -0.44, -0.16), Vec3::new(0.18, 0.1, -0.16), Vec3::new(-0.18, 0.1, -0.16)],
            );
            mesh.paint(Material::Panel);
            for y in [-0.4_f32, -0.33] {
                mesh.block([-0.12, y - 0.02, -0.16], [0.12, y + 0.02, -0.15]);
            }
            // Stabilizer spades splayed out behind, dug in when it fires.
            for x in [-1.0_f32, 1.0] {
                mesh.paint(Material::Metal);
                mesh.beam([x * 0.14, -0.42, -0.3], [x * 0.3, -0.45, -0.45], 0.03, 0.02);
                mesh.paint(Material::Hull);
                mesh.bevel([x * 0.3 - 0.07, -0.49, -0.5], [x * 0.3 + 0.07, -0.44, -0.42], 0.01);
            }
        }
        // An engineer's hull, longer, with a gun turret over its right track: it fights too.
        Shape::CombatEngineerHull => {
            mesh.paint(Material::Metal);
            // Tracks or wheels, crawling as it drives.
            mesh.motion = motion::TREAD;
            for (low, high) in [(-0.39_f32, -0.24_f32), (0.24, 0.39)] {
                mesh.bevel([low, -0.5, -0.5], [high, 0.36, -0.3], 0.04);
            }
            mesh.motion = 0;
            mesh.paint(Material::Hull);
            for (low, high) in [(-0.395_f32, -0.22_f32), (0.22, 0.395)] {
                mesh.block([low, -0.5, -0.3], [high, 0.36, -0.27]);
            }
            mesh.cuboid(
                [Vec3::new(-0.24, -0.46, -0.46), Vec3::new(0.24, -0.46, -0.46), Vec3::new(0.24, 0.34, -0.46), Vec3::new(-0.24, 0.34, -0.46)],
                [Vec3::new(-0.24, -0.46, -0.18), Vec3::new(0.24, -0.46, -0.18), Vec3::new(0.24, 0.14, -0.18), Vec3::new(-0.24, 0.14, -0.18)],
            );
            mesh.paint(Material::Trim);
            mesh.bevel([-0.2, -0.46, -0.18], [0.2, -0.38, -0.14], 0.02);
            // Its gun over its right track is a `Shape::PintleGun` of its own, which turns to aim.
            // A dozer blade across the front, wider than the tracks, on push arms.
            mesh.paint(Material::Metal);
            for x in [-0.3_f32, 0.3] {
                mesh.beam([x, 0.2, -0.36], [x, 0.41, -0.42], 0.025, 0.025);
            }
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [Vec3::new(-0.46, 0.4, -0.5), Vec3::new(0.46, 0.4, -0.5), Vec3::new(0.46, 0.46, -0.5), Vec3::new(-0.46, 0.46, -0.5)],
                [Vec3::new(-0.46, 0.43, -0.31), Vec3::new(0.46, 0.43, -0.31), Vec3::new(0.46, 0.49, -0.31), Vec3::new(-0.46, 0.49, -0.31)],
            );
            mesh.paint(Material::Trim);
            mesh.cuboid(
                [Vec3::new(-0.46, 0.43, -0.31), Vec3::new(0.46, 0.43, -0.31), Vec3::new(0.46, 0.49, -0.31), Vec3::new(-0.46, 0.49, -0.31)],
                [Vec3::new(-0.46, 0.432, -0.29), Vec3::new(0.46, 0.432, -0.29), Vec3::new(0.46, 0.492, -0.29), Vec3::new(-0.46, 0.492, -0.29)],
            );
        }
        // A team-colored twin anti-aircraft gun on a mount, for a truck's bed.
        Shape::TruckAntiAir => {
            mesh.frustum([0.0, -0.08], [-0.16, -0.06], [0.12, 0.11], 8);
            mesh.block([-0.11, -0.18, -0.06], [0.11, 0.04, 0.06]);
            mesh.paint(Material::Metal);
            for x in [-0.065_f32, 0.065] {
                mesh.moving(motion::RECOIL, [x, -0.02, 0.0], |mesh| mesh.beam([x, -0.02, 0.0], [x, 0.3, 0.22], 0.028, 0.028));
                mesh.flash([x, 0.3, 0.22], 0.04);
            }
        }
        // A square team-colored turret with four barrels side by side, raised for aircraft.
        // A wide round gun tub in team colors, overhanging the hull either side, with four
        // barrels and a radar panel turning on a mast at its back.
        Shape::FlakTurret => {
            mesh.frustum([0.0, 0.0], [-0.1, 0.05], [0.27, 0.25], 12);
            mesh.paint(Material::Panel);
            mesh.frustum([0.0, 0.0], [0.05, 0.06], [0.2, 0.2], 12);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.1, -0.12, 0.06], [0.1, 0.08, 0.16], 0.03);
            mesh.paint(Material::Metal);
            for x in [-0.075_f32, -0.025, 0.025, 0.075] {
                mesh.moving(motion::RECOIL, [x, 0.04, 0.1], |mesh| mesh.beam([x, 0.04, 0.1], [x, 0.36, 0.26], 0.018, 0.018));
            }
            mesh.flash([0.0, 0.36, 0.26], 0.07);
            mesh.frustum([0.0, -0.2], [0.05, 0.28], [0.016, 0.012], 6);
            mesh.paint(Material::Trim);
            mesh.moving(motion::SPIN, [0.0, -0.2, 0.0], |mesh| {
                mesh.cuboid(
                    [Vec3::new(-0.13, -0.23, 0.26), Vec3::new(0.13, -0.23, 0.26), Vec3::new(0.13, -0.2, 0.26), Vec3::new(-0.13, -0.2, 0.26)],
                    [Vec3::new(-0.13, -0.19, 0.38), Vec3::new(0.13, -0.19, 0.38), Vec3::new(0.13, -0.16, 0.38), Vec3::new(-0.13, -0.16, 0.38)],
                );
            });
        }
        Shape::NavalTurret => mesh.turret([0.0, 0.0], [0.0, 0.09], 0.095, 2, 0.06, false),
        // Drawn as large as its ship (`TurretMount::scale`), where it stands on the deck.
        Shape::DeckGun => {
            mesh.turret([0.0, 0.0], [0.0, 0.15], 0.1, 1, 0.17, false);
            // A sighting hood on the drum's roof, so that it reads as a gun house from above.
            mesh.paint(Material::Hull);
            mesh.bevel([-0.05, -0.07, 0.15], [0.05, 0.0, 0.18], 0.012);
        }
        Shape::ShipAntiAir => mesh.anti_air_gun([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE),
        Shape::ShipSam => mesh.sam_rack([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE),
        // Hung from its foot, at the top of its box, under the aircraft's nose.
        Shape::ChinTurret => {
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.08, 0.0], [0.1, 0.12], 6);
            mesh.paint(Material::Trim);
            mesh.ball([0.0, 0.0, -0.2], 0.16, 7, 4);
            mesh.paint(Material::Glass);
            mesh.block([-0.05, 0.1, -0.16], [0.05, 0.15, -0.11]);
            mesh.paint(Material::Metal);
            for x in [-0.07_f32, 0.07] {
                mesh.moving(motion::RECOIL, [x, 0.0, -0.22], |mesh| {
                    mesh.beam([x, 0.0, -0.22], [x, 0.46, -0.22], 0.025, 0.025)
                });
                mesh.flash([x, 0.47, -0.22], 0.05);
            }
        }
        Shape::DorsalTurret => mesh.dorsal_turret([0.0, 0.0, 0.0], 0.2, false, Material::Hull),
        Shape::PintleGun => {
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [0.0, 0.2], [0.2, 0.17], 8);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.1, -0.12, 0.2], [0.1, 0.06, 0.26], 0.02);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, 0.05, 0.12], |mesh| {
                mesh.beam([0.0, 0.05, 0.12], [0.0, 0.48, 0.12], 0.045, 0.045)
            });
            mesh.flash([0.0, 0.49, 0.12], 0.08);
        }
        // A white-hot core, and four tongues of flame about it, all leaning out along +Y.
        Shape::MuzzleFlash => {
            mesh.paint(Material::Glow);
            mesh.body(
                0.0,
                &[
                    [-0.5, 0.05, 0.05, 0.0],
                    [-0.3, 0.3, 0.3, 0.0],
                    [0.0, 0.22, 0.22, 0.0],
                    [0.5, 0.0, 0.0, 0.0],
                ],
                6,
            );
            for index in 0..4 {
                let angle =
                    std::f32::consts::FRAC_PI_4 + index as f32 * std::f32::consts::FRAC_PI_2;
                let (x, z) = (angle.cos(), angle.sin());
                mesh.beam(
                    [x * 0.08, -0.4, z * 0.08],
                    [x * 0.48, -0.12, z * 0.48],
                    0.05,
                    0.03,
                );
            }
        }
        Shape::LaserTurret => {
            mesh.paint(Material::Trim);
            mesh.prism(&[[-0.08, -0.06], [0.08, -0.06], [0.08, 0.02], [0.04, 0.07], [-0.04, 0.07], [-0.08, 0.02]], [0.0, 0.065], [1.0, 0.85]);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.045, -0.065, 0.065], [0.045, 0.05, 0.115], 0.015);
            // The emitter: a long rod through cooling ribs, to a lens that glows, and flares as it fires.
            mesh.paint(Material::Metal);
            mesh.beam([0.0, 0.04, 0.09], [0.0, 0.21, 0.09], 0.013, 0.013);
            for y in [0.075_f32, 0.105, 0.135, 0.165] {
                mesh.block([-0.032, y, 0.064], [0.032, y + 0.009, 0.116]);
            }
            mesh.paint(Material::Glow);
            mesh.block([-0.02, LASER_LENS[0] - 0.0125, LASER_LENS[1] - 0.02], [0.02, LASER_LENS[0] + 0.0125, LASER_LENS[1] + 0.02]);
            mesh.flash([0.0, LASER_LENS[0] + 0.0225, LASER_LENS[1]], 0.035);
        }
        Shape::Beam => {
            mesh.paint(Material::Glow);
            mesh.beam([-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], 0.5, 0.5);
        }
        Shape::Cable => {
            mesh.paint(Material::Hull);
            mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.2]);
            mesh.paint(Material::Glow);
            mesh.block([-0.5, -0.2, 0.2], [0.5, 0.2, 0.5]);
        }
        Shape::JunctionBox => {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.46, -0.5, -0.5], [0.46, 0.5, 0.2], 0.12);
            // A team-colored band where the cable plugs in, either side.
            mesh.paint(Material::Trim);
            mesh.block([-0.5, -0.2, -0.3], [0.5, 0.2, 0.0]);
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [0.2, 0.5], [0.22, 0.16], 8);
        }
        Shape::SelectionRing => {
            const SEGMENTS: usize = 24;
            const INNER: f32 = 0.42;
            let at = |index: usize, radius: f32, z: f32| {
                let angle = 0.13 + index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
                Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
            };
            for index in 0..SEGMENTS {
                let next = (index + 1) % SEGMENTS;
                let corners = |z: f32| [at(index, INNER, z), at(next, INNER, z), at(next, 0.5, z), at(index, 0.5, z)];
                mesh.cuboid(corners(-0.5), corners(0.5));
            }
        }
        Shape::SurveyHeavyTankHull => {
            mesh.survey_skirted_slab(0.49, [-0.47, 0.34], 0.2, [-0.46, -0.07]);
            mesh.paint(Material::Glass);
            mesh.block([-0.22, 0.27, -0.25], [0.22, 0.3, -0.14]);
        }
        Shape::SurveyTankHull => {
            mesh.survey_skirted_slab(0.4, [-0.48, 0.38], 0.13, [-0.46, -0.09]);
            mesh.paint(Material::Glass);
            mesh.block([-0.2, 0.36, -0.3], [0.2, 0.385, -0.16]);
            mesh.paint(Material::Panel);
            mesh.block([-0.18, -0.44, -0.095], [0.18, -0.3, -0.08]);
        }
        Shape::SurveyTank => {
            mesh.paint(Material::Hull);
            mesh.lens([0.0, -0.05], -0.1, [0.19, 0.2], 0.19);
            mesh.paint(Material::Panel);
            mesh.prism(&ellipse([0.0, -0.05], [0.19, 0.2], 20), [-0.06, -0.045], [0.985, 0.98]);
            mesh.paint(Material::Glass);
            mesh.block([0.05, 0.1, -0.04], [0.13, 0.13, 0.04]);
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[0.06, 0.06, 0.05, 0.01], [0.18, 0.04, 0.035, 0.015]], 10);
            mesh.survey_gun([0.0, 0.15, 0.015], 0.49, 0.028, &[0.28, 0.35]);
        }
        Shape::SurveyBotLegs => {
            mesh.survey_pillar_legs(0.2, 0.06, [0.0, 0.0], 0.07);
        }
        Shape::SurveyBot => {
            // A smooth egg of a body, an array face, and a gun pod flowing off the right side.
            mesh.paint(Material::Hull);
            mesh.pod([0.0, 0.0], [-0.04, 0.4], [0.22, 0.19]);
            mesh.paint(Material::Trim);
            mesh.prism(&ellipse([0.0, 0.0], [0.22, 0.19], 20), [0.12, 0.145], [1.004, 1.004]);
            mesh.paint(Material::Glass);
            mesh.block([-0.12, 0.16, 0.2], [0.08, 0.19, 0.3]);
            mesh.paint(Material::Hull);
            mesh.body(0.3, &[[-0.1, 0.02, 0.02, 0.18], [-0.04, 0.06, 0.06, 0.18], [0.14, 0.06, 0.06, 0.18], [0.2, 0.04, 0.04, 0.18]], 10);
            mesh.survey_gun([0.3, 0.18, 0.18], 0.5, 0.028, &[0.28, 0.36]);
        }
        Shape::SurveyHeavyWalkerLegs => {
            mesh.survey_pillar_legs(0.3, 0.09, [0.02, -0.02], 0.11);
        }
        Shape::SurveyHeavyWalker => {
            // One broad egg across both shoulders, gold foil round its waist, a black-glass array
            // face in front, and a shrouded gun flowing out of each end. Its shield emitters glow on top.
            mesh.paint(Material::Hull);
            mesh.pod([0.0, 0.0], [-0.08, 0.34], [0.46, 0.21]);
            mesh.paint(Material::Panel);
            mesh.prism(&ellipse([0.0, 0.0], [0.46, 0.21], 20), [0.07, 0.09], [1.004, 1.004]);
            mesh.paint(Material::Trim);
            mesh.prism(&ellipse([0.0, 0.0], [0.46, 0.21], 20), [0.18, 0.2], [0.97, 0.965]);
            mesh.paint(Material::Glass);
            mesh.block([-0.18, 0.18, 0.1], [0.18, 0.205, 0.22]);
            for x in [-0.38_f32, 0.38] {
                mesh.survey_gun([x, 0.12, 0.14], 0.48, 0.042, &[0.26, 0.33, 0.4]);
            }
            mesh.paint(Material::Glow);
            for x in [-0.22_f32, 0.22] {
                mesh.ball([x, -0.04, 0.33], 0.05, 6, 3);
            }
        }
        Shape::SurveyArtilleryHull => {
            mesh.survey_skirted_slab(0.23, [-0.46, 0.14], 0.08, [-0.46, -0.22]);
            mesh.paint(Material::Panel);
            mesh.block([-0.1, -0.42, -0.225], [0.1, -0.28, -0.21]);
        }
        Shape::SurveyArtillery => {
            // A ceramic lens for a cradle, and a long thin barrel ringed with collars, raised to fire.
            mesh.paint(Material::Hull);
            mesh.lens([0.0, -0.14], -0.22, [0.13, 0.2], 0.2);
            mesh.paint(Material::Glass);
            mesh.block([0.04, 0.02, -0.15], [0.1, 0.045, -0.06]);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, -0.2, -0.06], |mesh| {
                mesh.beam([0.0, -0.2, -0.06], [0.0, 0.47, 0.14], 0.03, 0.03);
                for along in [0.3_f32, 0.48, 0.66] {
                    let at = |t: f32| [0.0, -0.2 + 0.67 * t, -0.06 + 0.2 * t];
                    mesh.beam(at(along), at(along + 0.04), 0.045, 0.045);
                }
                mesh.paint(Material::Hull);
                mesh.beam([0.0, 0.41, 0.122], [0.0, 0.47, 0.14], 0.042, 0.042);
            });
            mesh.flash([0.0, 0.47, 0.14], 0.06);
        }
        Shape::SurveyWheeledHull => {
            mesh.survey_skirted_slab(0.2, [-0.48, 0.48], 0.1, [-0.46, -0.24]);
            mesh.paint(Material::Glass);
            mesh.block([-0.12, 0.3, -0.24], [0.12, 0.46, -0.225]);
            mesh.paint(Material::Panel);
            mesh.block([-0.12, -0.44, -0.245], [0.12, -0.2, -0.23]);
        }
        Shape::SurveyTruckAntiAir => {
            // A black-glass tracking array leaning back on a ceramic lens, a thin rail gun either side.
            mesh.paint(Material::Hull);
            mesh.lens([0.0, -0.07], -0.16, [0.13, 0.14], 0.14);
            mesh.paint(Material::Glass);
            mesh.cuboid(
                [Vec3::new(-0.07, -0.02, -0.04), Vec3::new(0.07, -0.02, -0.04), Vec3::new(0.07, 0.01, -0.04), Vec3::new(-0.07, 0.01, -0.04)],
                [Vec3::new(-0.07, 0.04, 0.14), Vec3::new(0.07, 0.04, 0.14), Vec3::new(0.07, 0.07, 0.14), Vec3::new(-0.07, 0.07, 0.14)],
            );
            mesh.paint(Material::Metal);
            for x in [-0.12_f32, 0.12] {
                mesh.moving(motion::RECOIL, [x, -0.02, 0.0], |mesh| {
                    mesh.beam([x, -0.02, 0.0], [x, 0.3, 0.22], 0.022, 0.03);
                    mesh.paint(Material::Hull);
                    mesh.beam([x, 0.26, 0.192], [x, 0.3, 0.22], 0.03, 0.036);
                    mesh.paint(Material::Metal);
                });
                mesh.flash([x, 0.3, 0.22], 0.04);
            }
        }
        Shape::SurveyFlakHull => {
            mesh.survey_skirted_slab(0.22, [-0.5, 0.48], 0.1, [-0.46, -0.2]);
            mesh.paint(Material::Glass);
            mesh.block([-0.13, 0.4, -0.3], [0.13, 0.475, -0.21]);
        }
        Shape::SurveyFlakTurret => {
            mesh.paint(Material::Hull);
            mesh.lens([0.0, 0.0], -0.1, [0.26, 0.25], 0.2);
            mesh.paint(Material::Trim);
            mesh.prism(&ellipse([0.0, 0.0], [0.26, 0.25], 20), [-0.05, -0.03], [0.99, 0.985]);
            mesh.paint(Material::Metal);
            for x in [-0.075_f32, -0.025, 0.025, 0.075] {
                mesh.moving(motion::RECOIL, [x, 0.04, 0.1], |mesh| {
                    mesh.beam([x, 0.04, 0.1], [x, 0.36, 0.26], 0.014, 0.014);
                    mesh.paint(Material::Hull);
                    mesh.beam([x, 0.32, 0.24], [x, 0.36, 0.26], 0.02, 0.02);
                    mesh.paint(Material::Metal);
                });
            }
            mesh.flash([0.0, 0.36, 0.26], 0.07);
            // A black-glass array leaning back behind the guns.
            mesh.paint(Material::Glass);
            mesh.cuboid(
                [Vec3::new(-0.14, -0.2, 0.06), Vec3::new(0.14, -0.2, 0.06), Vec3::new(0.14, -0.16, 0.06), Vec3::new(-0.14, -0.16, 0.06)],
                [Vec3::new(-0.14, -0.24, 0.28), Vec3::new(0.14, -0.24, 0.28), Vec3::new(0.14, -0.2, 0.28), Vec3::new(-0.14, -0.2, 0.28)],
            );
        }
        Shape::SurveyMissileTruck => {
            mesh.survey_skirted_slab(0.17, [-0.5, 0.48], 0.08, [-0.46, -0.27]);
            mesh.paint(Material::Hull);
            mesh.prism(&rounded_outline(0.14, [0.28, 0.47], 0.06), [-0.27, -0.13], [1.0, 0.9]);
            mesh.paint(Material::Glass);
            mesh.block([-0.1, 0.455, -0.22], [0.1, 0.475, -0.15]);
        }
        Shape::SurveyMissileRack => {
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.1], [-0.27, -0.22], [0.07, 0.06], 8);
            let (back, front) = ([0.0, -0.4, -0.18], [0.0, 0.2, -0.08]);
            mesh.paint(Material::Hull);
            mesh.beam(back, front, 0.1, 0.075);
            let along = (Vec3::from(front) - Vec3::from(back)).normalize();
            let up = Vec3::X.cross(along).normalize();
            // A black-glass lid along its top, and the tubes' mouths dark in its ceramic face.
            mesh.paint(Material::Glass);
            let lid = |at: Vec3| at + up * 0.076;
            mesh.beam(lid(Vec3::from(back) + along * 0.05).to_array(), lid(Vec3::from(front) - along * 0.03).to_array(), 0.07, 0.006);
            mesh.paint(Material::Metal);
            for x in [-0.05_f32, 0.0, 0.05] {
                for lift in [-0.035_f32, 0.035] {
                    let cap = Vec3::from(front) + Vec3::X * x + up * lift;
                    mesh.beam(cap.to_array(), (cap + along * 0.02).to_array(), 0.018, 0.022);
                    mesh.launcher_mouth((cap + along * 0.02).to_array(), 0.025);
                }
            }
        }
        Shape::SurveyShieldCarrier => {
            mesh.survey_skirted_slab(0.4, [-0.46, 0.46], 0.16, [-0.46, -0.22]);
            mesh.paint(Material::Glass);
            mesh.block([-0.22, 0.44, -0.36], [0.22, 0.465, -0.26]);
        }
        Shape::SurveyShieldEmitter => {
            // A ceramic plinth under three stacked rings of light, pulsing, with gold foil round
            // its foot.
            mesh.paint(Material::Hull);
            mesh.prism(&rounded_outline(0.22, [-0.3, 0.14], 0.1), [-0.22, -0.12], [1.0, 0.95]);
            mesh.paint(Material::Panel);
            mesh.frustum([0.0, -0.08], [-0.12, -0.1], [0.2, 0.2], 16);
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.08], [-0.1, 0.1], [0.05, 0.04], 8);
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
                for (z, radius) in [(-0.06_f32, 0.3_f32), (0.02, 0.24), (0.09, 0.16)] {
                    mesh.frustum([0.0, -0.08], [z, z + 0.025], [radius, radius], 16);
                }
                mesh.ball([0.0, -0.08, 0.13], 0.04, 8, 4);
            });
        }
        Shape::SurveyCasemateHull => {
            mesh.survey_skirted_slab(0.27, [-0.48, 0.24], 0.1, [-0.46, -0.16]);
            mesh.paint(Material::Metal);
            for x in [-1.0_f32, 1.0] {
                mesh.beam([x * 0.14, -0.42, -0.36], [x * 0.2, -0.45, -0.45], 0.03, 0.02);
            }
        }
        Shape::SurveyHeavyArtillery => {
            mesh.paint(Material::Hull);
            mesh.lens([0.0, -0.16], -0.16, [0.18, 0.26], 0.22);
            mesh.paint(Material::Panel);
            mesh.prism(&ellipse([0.0, -0.16], [0.18, 0.26], 20), [-0.12, -0.105], [0.985, 0.98]);
            mesh.paint(Material::Glass);
            mesh.block([0.06, 0.06, -0.1], [0.13, 0.085, 0.0]);
            mesh.paint(Material::Metal);
            mesh.moving(motion::RECOIL, [0.0, 0.0, -0.02], |mesh| {
                mesh.beam([0.0, 0.0, -0.02], [0.0, 0.48, 0.16], 0.04, 0.04);
                for along in [0.25_f32, 0.42, 0.59, 0.76] {
                    let at = |t: f32| [0.0, 0.48 * t, -0.02 + 0.18 * t];
                    mesh.beam(at(along), at(along + 0.04), 0.06, 0.06);
                }
                mesh.paint(Material::Hull);
                mesh.beam([0.0, 0.43, 0.141], [0.0, 0.48, 0.16], 0.056, 0.056);
            });
            mesh.flash([0.0, 0.48, 0.16], 0.07);
        }
        Shape::SurveyGrenadierWalker => {
            mesh.paint(Material::Hull);
            mesh.pod([0.0, 0.02], [-0.04, 0.26], [0.3, 0.18]);
            mesh.paint(Material::Trim);
            mesh.prism(&ellipse([0.0, 0.02], [0.3, 0.18], 20), [0.06, 0.085], [1.004, 1.004]);
            mesh.paint(Material::Glass);
            mesh.block([-0.12, 0.17, 0.08], [0.12, 0.2, 0.17]);
            mesh.paint(Material::Hull);
            for x in [-0.4_f32, 0.4] {
                mesh.pod([x, 0.02], [0.0, 0.18], [0.07, 0.12]);
            }
            // A smooth ceramic launcher pod over its back, the four tubes' mouths dark in its face.
            mesh.moving(motion::RECOIL, [0.0, -0.1, 0.3], |mesh| {
                mesh.paint(Material::Hull);
                mesh.cuboid(
                    [Vec3::new(-0.29, -0.32, 0.18), Vec3::new(0.29, -0.32, 0.18), Vec3::new(0.29, 0.1, 0.33), Vec3::new(-0.29, 0.1, 0.33)],
                    [Vec3::new(-0.27, -0.3, 0.32), Vec3::new(0.27, -0.3, 0.32), Vec3::new(0.27, 0.12, 0.46), Vec3::new(-0.27, 0.12, 0.46)],
                );
                mesh.paint(Material::Metal);
                for x in [-0.21_f32, -0.07, 0.07, 0.21] {
                    mesh.body(x, &[[0.1, 0.05, 0.05, 0.42], [0.14, 0.05, 0.05, 0.432]], 8);
                }
            });
            for x in [-0.21_f32, -0.07, 0.07, 0.21] {
                mesh.flash([x, 0.14, 0.44], 0.055);
            }
        }
        Shape::SurveySiegeWalker => {
            mesh.paint(Material::Hull);
            mesh.pod([0.0, -0.02], [-0.06, 0.34], [0.3, 0.25]);
            mesh.paint(Material::Trim);
            mesh.prism(&ellipse([0.0, -0.02], [0.3, 0.25], 20), [0.1, 0.125], [1.004, 1.004]);
            mesh.paint(Material::Panel);
            mesh.prism(&ellipse([0.0, -0.02], [0.3, 0.25], 20), [0.04, 0.055], [0.99, 0.99]);
            mesh.paint(Material::Glass);
            mesh.block([-0.22, 0.2, 0.14], [0.02, 0.225, 0.24]);
            mesh.paint(Material::Hull);
            mesh.body(0.18, &[[-0.2, 0.03, 0.03, 0.38], [-0.12, 0.1, 0.09, 0.38], [0.04, 0.1, 0.09, 0.38], [0.12, 0.07, 0.065, 0.38]], 10);
            mesh.survey_gun([0.18, 0.1, 0.38], 0.5, 0.06, &[0.2, 0.28, 0.36]);
        }
        Shape::SurveyEngineerHull => {
            mesh.survey_skirted_slab(0.47, [-0.46, 0.44], 0.16, [-0.46, -0.18]);
            mesh.paint(Material::Panel);
            mesh.block([-0.2, -0.42, -0.185], [0.2, -0.16, -0.17]);
        }
        Shape::SurveyCombatEngineerHull => {
            mesh.survey_skirted_slab(0.39, [-0.5, 0.36], 0.13, [-0.46, -0.18]);
            mesh.paint(Material::Metal);
            for x in [-0.3_f32, 0.3] {
                mesh.beam([x, 0.2, -0.36], [x, 0.41, -0.42], 0.025, 0.025);
            }
            mesh.paint(Material::Hull);
            mesh.prism(&rounded_outline(0.46, [0.4, 0.49], 0.04), [-0.5, -0.31], [1.0, 1.0]);
            mesh.paint(Material::Trim);
            mesh.prism(&rounded_outline(0.462, [0.398, 0.492], 0.04), [-0.36, -0.34], [1.0, 1.0]);
        }
        Shape::SurveyLandScout => {
            mesh.survey_skirted_slab(0.2, [-0.46, 0.46], 0.1, [-0.46, -0.24]);
            mesh.paint(Material::Hull);
            mesh.prism(&rounded_outline(0.13, [-0.12, 0.17], 0.07), [-0.24, -0.12], [1.0, 0.9]);
            mesh.paint(Material::Glass);
            mesh.block([-0.1, 0.16, -0.21], [0.1, 0.175, -0.15]);
            // A black-glass array on a mast, turning as it scans.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.3], [-0.24, 0.18], [0.02, 0.016], 6);
            mesh.moving(motion::SPIN, [0.0, -0.3, 0.0], |mesh| {
                mesh.paint(Material::Glass);
                mesh.cuboid(
                    [Vec3::new(-0.2, -0.32, 0.16), Vec3::new(0.2, -0.32, 0.16), Vec3::new(0.2, -0.29, 0.16), Vec3::new(-0.2, -0.29, 0.16)],
                    [Vec3::new(-0.2, -0.28, 0.32), Vec3::new(0.2, -0.28, 0.32), Vec3::new(0.2, -0.25, 0.32), Vec3::new(-0.2, -0.25, 0.32)],
                );
                mesh.paint(Material::Panel);
                mesh.block([-0.21, -0.335, 0.15], [0.21, -0.245, 0.165]);
            });
        }
        Shape::SurveyHoverHull => {
            // A sealed oval: a gunmetal skirt with a ring of light where it meets the water or the
            // ground, the ceramic deck over it with the team's band, and black-glass vents astern.
            let outline = rounded_outline(0.36, [-0.5, 0.5], 0.22);
            mesh.paint(Material::Glow);
            mesh.prism(&outline, [-0.5, -0.47], [0.9, 0.92]);
            mesh.paint(Material::Metal);
            mesh.prism(&outline, [-0.47, -0.36], [0.92, 1.0]);
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.36, -0.25], [0.98, 0.98]);
            mesh.paint(Material::Trim);
            mesh.prism(&outline, [-0.25, -0.22], [0.985, 0.985]);
            mesh.paint(Material::Hull);
            mesh.prism(&outline, [-0.22, -0.1], [0.98, 0.86]);
            mesh.paint(Material::Glass);
            for x in [-0.15_f32, 0.15] {
                mesh.block([x - 0.08, -0.44, -0.2], [x + 0.08, -0.3, -0.105]);
            }
            mesh.paint(Material::Panel);
            mesh.block([-0.2, 0.1, -0.11], [0.2, 0.3, -0.095]);
        }
        // The Survey Directorate's ships are multi-hulls (Cody, 2026-12-12: each navy its own
        // shapes and silhouettes): from above wide and pronged where a Garrison ship is one
        // blade, every edge rounded, bows blunt and round. The guns stand where the shared
        // ships' do, down the middle hull.
        Shape::SurveyFrigate => {
            // A catamaran: two slim hulls under one wing deck, a raised pad forward for its gun.
            if MONOHULL {
                mesh.survey_hull(&survey_side(0.118, 0.18), 0.06);
            } else {
                for x in [-0.09_f32, 0.09] {
                    mesh.survey_float(x, [-0.5, 0.5], 0.04, -0.2);
                }
                mesh.survey_wing_deck(0.12, [-0.4, 0.26], -0.19);
                mesh.paint(Material::Hull);
                mesh.lens([0.0, 0.2], -0.19, [0.07, 0.08], 0.03);
                mesh.paint(Material::Trim);
                mesh.prism(&rounded_outline(0.124, [-0.4, 0.26], 0.04), [-0.245, -0.225], [1.0, 1.0]);
            }
            mesh.survey_teardrop(0.075, [-0.27, 0.1], 0.0);
            mesh.survey_mast(-0.05, -0.02, 0.38, 0.05);
            // A gold-foiled helipad on the stern.
            mesh.paint(Material::Panel);
            mesh.frustum([0.0, -0.345], [-0.19, -0.18], [0.085, 0.085], 16);
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, -0.345], [-0.18, -0.176], [0.05, 0.05], 16);
        }
        Shape::SurveyDestroyer => {
            // A trimaran: a long, lean middle hull and an outrigger either side amidships.
            mesh.survey_hull(&survey_side(if MONOHULL { 0.076 } else { 0.068 }, 0.12), 0.1);
            if !MONOHULL {
                for x in [-0.15_f32, 0.15] {
                    mesh.survey_float(x, [-0.36, 0.14], 0.028, -0.22);
                }
                mesh.survey_wing_deck(0.15, [-0.3, 0.06], -0.215);
            }
            // One long, low sealed deckhouse instead of funnels, rising to the bridge forward.
            mesh.survey_teardrop(0.058, [-0.32, 0.22], 0.04);
            mesh.survey_mast(0.08, 0.05, 0.42, 0.04);
            mesh.paint(Material::Metal);
            let tubes = if MONOHULL { 0.058 } else { 0.15 };
            for x in [-tubes, tubes] {
                mesh.beam([x, -0.3, -0.2], [x, -0.2, -0.2], 0.012, 0.012);
            }
        }
        Shape::SurveyCruiser => {
            // A trimaran whose outriggers carry its radar domes: from above still a cross.
            mesh.survey_hull(&survey_side(if MONOHULL { 0.125 } else { 0.1 }, 0.18), 0.08);
            let domes = if MONOHULL { 0.15 } else { 0.2 };
            if MONOHULL {
                // A round-ended sponson across it amidships carries its radar domes past its sides.
                mesh.paint(Material::Hull);
                mesh.prism(&rounded_outline(0.2, [-0.07, 0.07], 0.06), [-0.3, -0.21], [1.0, 1.0]);
            } else {
                for x in [-0.2_f32, 0.2] {
                    mesh.survey_float(x, [-0.3, 0.2], 0.04, -0.22);
                }
                mesh.survey_wing_deck(0.2, [-0.16, 0.12], -0.215);
            }
            mesh.survey_teardrop(0.09, [-0.24, 0.11], 0.0);
            // Its cruise missile cells, a flush field of dark hatches in gold foil down the spine.
            for (y0, y1, z) in [(0.12_f32, 0.3_f32, -0.16_f32)] {
                mesh.paint(Material::Panel);
                mesh.bevel([-0.07, y0, z], [0.07, y1, z + 0.012], 0.006);
                mesh.paint(Material::Metal);
                for x in [-0.035_f32, 0.0, 0.035] {
                    mesh.block([x - 0.012, y0 + 0.02, z + 0.012], [x + 0.012, y1 - 0.02, z + 0.016]);
                    mesh.launcher_mouth([x, (y0 + y1) * 0.5, z + 0.016], 0.03);
                }
            }
            mesh.sealed(|mesh| {
                for foot in missile_defense_mounts(Shape::SurveyCruiser) {
                    mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 40.0);
                }
            });
            mesh.survey_teardrop(0.05, [-0.08, 0.08], 0.16);
            for x in [-domes, domes] {
                mesh.paint(Material::Glass);
                mesh.frustum([x, 0.0], [-0.21, -0.12], [0.07, 0.045], 8);
                mesh.frustum([x, 0.0], [-0.12, -0.09], [0.045, 0.0], 8);
            }
            mesh.survey_mast(-0.12, 0.0, 0.4, 0.06);
        }
        Shape::SurveyBattleship => {
            // A long, heavy trimaran, the biggest of them: a broad middle hull for its three
            // turrets, outriggers the length of its citadel, and a wing deck between.
            mesh.survey_hull(&survey_side(if MONOHULL { 0.163 } else { 0.14 }, 0.22), 0.06);
            if !MONOHULL {
                for x in [-0.27_f32, 0.27] {
                    mesh.survey_float(x, [-0.44, 0.24], 0.05, -0.22);
                }
                mesh.survey_wing_deck(0.27, [-0.3, 0.08], -0.205);
            }
            // One great sealed citadel amidships, stepped once, clear of the turrets.
            mesh.survey_teardrop(0.12, [-0.25, 0.06], -0.02);
            mesh.survey_teardrop(0.08, [-0.2, 0.03], 0.1);
            mesh.sealed(|mesh| {
                for foot in missile_defense_mounts(Shape::SurveyBattleship) {
                    mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 92.0);
                }
            });
            mesh.survey_mast(-0.06, 0.07, 0.46, 0.06);
            // The middle turret's barbette, a lens it stands on to fire over the front one.
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.109], [-0.16, -0.11], [0.095, 0.085], 12);
        }
        Shape::SurveyBattlecruiser => {
            // A swept arrowhead: a long, narrow middle hull and short outriggers well aft,
            // reaching back past its stern like barbs.
            mesh.survey_hull(&survey_side(if MONOHULL { 0.087 } else { 0.08 }, 0.16), 0.0);
            if !MONOHULL {
                for x in [-0.2_f32, 0.2] {
                    mesh.survey_float(x, [-0.5, -0.04], 0.035, -0.22);
                }
                mesh.paint(Material::Hull);
                for sign in [-1.0_f32, 1.0] {
                    let wing = [[0.06, -0.3], [0.2, -0.36], [0.2, -0.14], [0.06, 0.12]].map(|[x, y]| [x * sign, y]);
                    mesh.prism(&wing, [-0.27, -0.215], [0.9, 1.0]);
                }
                mesh.paint(Material::Glow);
                mesh.block([-0.17, -0.37, -0.26], [0.17, -0.355, -0.235]);
            }
            // A sealed teardrop tower, swept forward to a point, and no funnels.
            mesh.survey_teardrop(0.082, [-0.27, 0.1], -0.04);
            mesh.survey_teardrop(0.06, [-0.19, 0.08], 0.09);
            mesh.survey_mast(-0.03, 0.08, 0.44, 0.045);
            mesh.sealed(|mesh| {
                for foot in missile_defense_mounts(Shape::SurveyBattlecruiser) {
                    mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 86.0);
                }
            });
            // Its torpedo tubes, out of the front of each outrigger.
            mesh.paint(Material::Metal);
            let tubes = if MONOHULL { 0.07 } else { 0.2 };
            for x in [-tubes, tubes] {
                for tube in [-0.013_f32, 0.013] {
                    mesh.beam([x + tube, -0.08, -0.25], [x + tube, -0.02, -0.25], 0.009, 0.009);
                }
            }
            // The lenses its turrets stand on.
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 27.0 / 86.0], [-0.17, -0.16], [0.09, 0.085], 12);
            mesh.frustum([0.0, -31.0 / 86.0], [-0.21, -0.2], [0.09, 0.085], 12);
        }
        // The Survey Directorate's submarines are flat lens bodies with no sail, blended into
        // manta wings: from above a broad leaf, where the Garrison's are a slim hull with a
        // conning tower.
        Shape::SurveySubmarine => {
            mesh.paint(Material::Hull);
            mesh.pod([0.0, -0.02], [-0.5, -0.25], [0.11, 0.48]);
            for sign in [-1.0_f32, 1.0] {
                let wing = [[0.06, -0.36], [0.22, -0.4], [0.24, -0.3], [0.08, 0.18]].map(|[x, y]| [x * sign, y]);
                mesh.prism(&wing, [-0.4, -0.36], [1.0, 0.85]);
            }
            mesh.paint(Material::Trim);
            mesh.prism(&ellipse([0.0, -0.02], [0.112, 0.475], 20), [-0.37, -0.355], [1.0, 1.0]);
            // A black-glass sensor lens where a sail would be.
            mesh.paint(Material::Glass);
            mesh.lens([0.0, 0.12], -0.27, [0.04, 0.08], 0.03);
            mesh.paint(Material::Glow);
            mesh.block([-0.05, -0.5, -0.4], [0.05, -0.48, -0.36]);
            mesh.paint(Material::Metal);
            for x in [-0.03_f32, 0.03] {
                mesh.launcher_mouth([x, 0.44, -0.34], 0.016);
            }
        }
        Shape::SurveyMissileSubmarine => {
            // Broader, with its missile hatches in a gold-foiled field down its back.
            mesh.paint(Material::Hull);
            mesh.pod([0.0, -0.02], [-0.5, -0.2], [0.13, 0.48]);
            for sign in [-1.0_f32, 1.0] {
                let wing = [[0.07, -0.4], [0.26, -0.44], [0.28, -0.32], [0.1, 0.2]].map(|[x, y]| [x * sign, y]);
                mesh.prism(&wing, [-0.38, -0.34], [1.0, 0.85]);
            }
            mesh.paint(Material::Trim);
            mesh.prism(&ellipse([0.0, -0.02], [0.132, 0.475], 20), [-0.35, -0.335], [1.0, 1.0]);
            mesh.paint(Material::Panel);
            mesh.prism(&rounded_outline(0.1, [-0.41, 0.08], 0.05), [-0.215, -0.205], [1.0, 1.0]);
            mesh.paint(Material::Glass);
            mesh.lens([0.0, 0.22], -0.23, [0.045, 0.09], 0.03);
            for y in [-0.35_f32, -0.23, -0.11] {
                mesh.paint(Material::Metal);
                mesh.block([-0.07, y - 0.045, -0.205], [0.07, y + 0.045, -0.198]);
                mesh.paint(Material::Glow);
                mesh.block([-0.05, y - 0.032, -0.198], [0.05, y + 0.032, -0.192]);
                mesh.launcher_mouth([0.0, y, -0.192], 0.05);
            }
            mesh.paint(Material::Glow);
            mesh.weapon = 1;
            for y in [-0.025_f32, 0.035] {
                for x in [-0.045_f32, 0.045] {
                    mesh.block([x - 0.022, y - 0.02, -0.205], [x + 0.022, y + 0.02, -0.196]);
                    mesh.launcher_mouth([x, y, -0.196], 0.022);
                }
            }
            mesh.weapon = 0;
            mesh.block([-0.06, -0.5, -0.38], [0.06, -0.48, -0.34]);
        }
        Shape::SurveyEscortCorvette => {
            // Compact and almost round: a short, broad oval hull under its dome emitter.
            let outline = ellipse([0.0, -0.02], [0.2, 0.46], 24);
            mesh.paint(Material::Metal);
            mesh.prism(&outline, [-0.5, -0.46], [0.5, 0.6]);
            mesh.paint(Material::Hull);
            for pair in [[-0.46_f32, 0.6_f32], [-0.36, 0.86], [-0.27, 0.97], [-0.22, 1.0], [-0.2, 0.95]].windows(2) {
                mesh.prism(&outline, [pair[0][0], pair[1][0]], [pair[0][1], pair[1][1]]);
            }
            mesh.paint(Material::Trim);
            mesh.prism(&outline, [-0.26, -0.235], [0.985, 1.0]);
            mesh.paint(Material::Panel);
            mesh.prism(&ellipse([0.0, -0.13], [0.14, 0.16], 20), [-0.2, -0.19], [1.0, 1.0]);
            mesh.survey_teardrop(0.065, [-0.27, 0.2], 0.0);
            // The shield emitter: rings of light stacked on a tall mast.
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, -0.133], [0.0, 0.3], [0.03, 0.022], 8);
            mesh.paint(Material::Glow);
            for (z, radius) in [(0.3_f32, 0.13_f32), (0.37, 0.11), (0.44, 0.08)] {
                mesh.frustum([0.0, -0.133], [z, z + 0.035], [radius, radius], 16);
            }
            mesh.ball([0.0, -0.133, 0.48], 0.02, 6, 3);
        }
        Shape::SurveyTorpedoBoat => {
            mesh.survey_hull(&[[0.208, -0.5], [0.208, -0.167], [0.015, 0.5]], 0.05);
            mesh.paint(Material::Hull);
            mesh.prism(&rounded_outline(0.1, [-0.38, -0.14], 0.06), [-0.2, -0.08], [1.0, 0.85]);
            mesh.paint(Material::Glass);
            mesh.prism(&rounded_outline(0.07, [-0.3, -0.16], 0.04), [-0.08, -0.04], [1.0, 0.8]);
            mesh.paint(Material::Metal);
            for x in [-0.17_f32, 0.17] {
                mesh.body(x, &[[-0.46, 0.03, 0.03, -0.19], [-0.2, 0.03, 0.03, -0.19]], 6);
            }
            mesh.paint(Material::Panel);
            mesh.prism(&[[-0.1, 0.0], [0.0, 0.1], [0.0, 0.33]], [-0.2, -0.15], [1.0, 1.0]);
            mesh.prism(&[[0.0, 0.1], [0.1, 0.0], [0.0, 0.33]], [-0.2, -0.15], [1.0, 1.0]);
            mesh.survey_mast(-0.26, -0.06, 0.2, 0.03);
        }
        Shape::SurveyNavalTurret => mesh.survey_turret([0.0, 0.09], 0.095, 2, 0.06),
        Shape::SurveyDeckGun => mesh.survey_turret([0.0, 0.15], 0.1, 1, 0.17),
        Shape::SurveyShipAntiAir => mesh.sealed(|mesh| mesh.anti_air_gun([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE)),
        Shape::SurveyShipSam => mesh.sealed(|mesh| mesh.sam_rack([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE)),
        Shape::SurveyLaserTurret => {
            mesh.paint(Material::Hull);
            mesh.frustum([0.0, 0.0], [0.0, 0.065], [0.08, 0.068], 12);
            mesh.paint(Material::Trim);
            mesh.frustum([0.0, 0.0], [0.03, 0.042], [0.0745, 0.072], 12);
            mesh.paint(Material::Hull);
            mesh.prism(&rounded_outline(0.045, [-0.065, 0.05], 0.03), [0.065, 0.115], [1.0, 0.9]);
            mesh.paint(Material::Metal);
            mesh.beam([0.0, 0.04, 0.09], [0.0, 0.21, 0.09], 0.013, 0.013);
            for y in [0.08_f32, 0.12, 0.16] {
                mesh.block([-0.028, y, 0.068], [0.028, y + 0.012, 0.112]);
            }
            mesh.paint(Material::Glow);
            mesh.block([-0.02, LASER_LENS[0] - 0.0125, LASER_LENS[1] - 0.02], [0.02, LASER_LENS[0] + 0.0125, LASER_LENS[1] + 0.02]);
            mesh.flash([0.0, LASER_LENS[0] + 0.0225, LASER_LENS[1]], 0.035);
        }
        Shape::SurveyAircraft => {
            mesh.survey_wing_body(&[[-0.48, 0.08, 0.035, 0.0], [-0.15, 0.1, 0.05, 0.0], [0.15, 0.07, 0.045, 0.0], [0.38, 0.035, 0.025, -0.005], [0.5, 0.005, 0.005, -0.01]], [0.06, 0.42], [-0.46, 0.12], [-0.46, -0.36], [0.018, 0.004], 0.0, &[[0.08, 0.02, 0.012, 0.04], [0.18, 0.04, 0.025, 0.045], [0.3, 0.008, 0.006, 0.03]]);
            mesh.paint(Material::Metal);
            for x in [-0.1_f32, 0.1] {
                mesh.moving(motion::RECOIL, [x, 0.06, -0.02], |mesh| mesh.beam([x, 0.06, -0.02], [x, 0.3, -0.02], 0.01, 0.01));
                mesh.flash([x, 0.31, -0.02], 0.025);
            }
        }
        Shape::SurveyScout => {
            mesh.survey_wing_body(&[[-0.5, 0.03, 0.02, 0.02], [-0.2, 0.05, 0.04, 0.01], [0.15, 0.06, 0.045, 0.0], [0.4, 0.04, 0.03, -0.01], [0.5, 0.008, 0.008, -0.02]], [0.04, 0.5], [-0.06, 0.08], [-0.03, 0.04], [0.012, 0.005], 0.03, &[[0.16, 0.025, 0.018, 0.035], [0.3, 0.02, 0.014, 0.03]]);
            mesh.paint(Material::Glass);
            mesh.block([-0.03, -0.1, -0.05], [0.03, 0.1, -0.04]);
        }
        Shape::SurveyBomber => {
            mesh.survey_wing_body(&[[-0.46, 0.1, 0.05, 0.02], [-0.2, 0.14, 0.09, 0.01], [0.1, 0.14, 0.11, 0.0], [0.35, 0.1, 0.08, -0.01], [0.48, 0.04, 0.03, -0.02]], [0.08, 0.48], [-0.42, 0.18], [-0.4, -0.22], [0.035, 0.008], 0.02, &[[0.28, 0.05, 0.025, 0.07], [0.37, 0.06, 0.035, 0.065], [0.45, 0.025, 0.015, 0.035]]);
            mesh.launcher_mouth([0.0, 0.05, -0.12], 0.06);
            mesh.paint(Material::Glow);
            for x in [-0.22_f32, 0.22] {
                mesh.block([x - 0.05, -0.32, 0.0], [x + 0.05, -0.3, 0.025]);
            }
        }
        Shape::SurveyAirSuperiority => {
            mesh.survey_wing_body(&[[-0.48, 0.09, 0.035, 0.01], [-0.18, 0.1, 0.05, 0.01], [0.12, 0.06, 0.04, 0.0], [0.38, 0.03, 0.022, -0.01], [0.5, 0.005, 0.005, -0.015]], [0.06, 0.44], [-0.48, 0.2], [-0.48, -0.4], [0.016, 0.004], 0.0, &[[0.2, 0.018, 0.012, 0.03], [0.3, 0.032, 0.02, 0.035], [0.42, 0.005, 0.004, 0.02]]);
            mesh.paint(Material::Metal);
            for x in [-0.05_f32, 0.05] {
                mesh.moving(motion::RECOIL, [x, 0.1, -0.01], |mesh| mesh.beam([x, 0.1, -0.01], [x, 0.3, -0.012], 0.009, 0.009));
                mesh.flash([x, 0.31, -0.012], 0.022);
            }
        }
        Shape::SurveyFighterBomber => {
            mesh.survey_wing_body(&[[-0.46, 0.09, 0.04, 0.0], [-0.1, 0.11, 0.055, 0.0], [0.2, 0.07, 0.045, 0.0], [0.4, 0.035, 0.03, -0.01], [0.5, 0.006, 0.006, -0.015]], [0.06, 0.4], [-0.46, 0.18], [-0.44, -0.28], [0.02, 0.005], 0.0, &[[0.14, 0.03, 0.02, 0.045], [0.24, 0.04, 0.03, 0.045], [0.34, 0.02, 0.015, 0.03]]);
            mesh.paint(Material::Metal);
            for x in [-0.3_f32, -0.18, 0.18, 0.3] {
                mesh.body(x, &[[-0.24, 0.008, 0.008, -0.04], [-0.18, 0.024, 0.024, -0.04], [-0.02, 0.024, 0.024, -0.04], [0.04, 0.01, 0.01, -0.04]], 6);
            }
            mesh.launcher_mouth([0.0, -0.05, -0.07], 0.04);
            mesh.weapon = 1;
            for x in [-0.062_f32, 0.062] {
                mesh.moving(motion::RECOIL, [x, 0.2, 0.0], |mesh| mesh.beam([x, 0.16, 0.005], [x, 0.4, -0.005], 0.012, 0.012));
                mesh.flash([x, 0.415, -0.005], 0.025);
            }
        }
        Shape::SurveyTorpedoBomber => {
            mesh.launcher_mouth([0.0, 0.0, -0.1], 0.04);
            mesh.survey_wing_body(&[[-0.3, 0.07, 0.04, 0.03], [0.0, 0.09, 0.06, 0.02], [0.3, 0.075, 0.06, 0.01], [0.44, 0.04, 0.03, 0.0], [0.5, 0.012, 0.012, -0.005]], [0.06, 0.5], [-0.2, 0.14], [-0.1, 0.06], [0.026, 0.008], 0.03, &[[0.3, 0.04, 0.025, 0.06], [0.4, 0.045, 0.03, 0.055], [0.46, 0.018, 0.014, 0.03]]);
            mesh.paint(Material::Metal);
            mesh.body(0.0, &[[-0.42, 0.006, 0.006, -0.1], [-0.36, 0.038, 0.038, -0.1], [0.16, 0.038, 0.038, -0.1], [0.2, 0.034, 0.034, -0.1]], 6);
            mesh.paint(Material::Hull);
            mesh.body(0.0, &[[0.2, 0.034, 0.034, -0.1], [0.28, 0.008, 0.008, -0.1]], 6);
            mesh.paint(Material::Metal);
            mesh.beam([0.0, -0.06, -0.06], [0.0, -0.06, -0.02], 0.01, 0.03);
            mesh.beam([0.0, 0.12, -0.06], [0.0, 0.12, -0.02], 0.01, 0.03);
        }
        Shape::SurveyStrategicBomber => {
            mesh.survey_wing_body(&[[-0.46, 0.12, 0.05, 0.02], [-0.2, 0.15, 0.08, 0.01], [0.1, 0.12, 0.08, 0.0], [0.35, 0.07, 0.05, -0.01], [0.5, 0.01, 0.01, -0.025]], [0.08, 0.5], [-0.46, 0.25], [-0.46, -0.34], [0.04, 0.008], 0.02, &[[0.32, 0.03, 0.015, 0.045], [0.39, 0.04, 0.022, 0.04], [0.45, 0.02, 0.01, 0.02]]);
            mesh.paint(Material::Glow);
            for x in [-0.3_f32, -0.16, 0.16, 0.3] {
                mesh.block([x - 0.04, -0.44, 0.0], [x + 0.04, -0.42, 0.03]);
            }
            mesh.paint(Material::Panel);
            mesh.block([-0.04, -0.2, -0.05], [0.04, 0.16, -0.035]);
            mesh.launcher_mouth([0.0, -0.02, -0.095], 0.04);
            mesh.sealed(|mesh| mesh.dorsal_turret([0.0, -0.4, 0.075], 0.03, true, Material::Trim));
        }
        Shape::SurveySpyPlane => {
            mesh.survey_wing_body(&[[-0.5, 0.04, 0.02, 0.0], [-0.2, 0.07, 0.035, 0.0], [0.2, 0.05, 0.03, 0.0], [0.42, 0.025, 0.018, -0.005], [0.5, 0.004, 0.004, -0.01]], [0.04, 0.34], [-0.42, 0.15], [-0.42, -0.28], [0.014, 0.005], 0.0, &[[0.24, 0.02, 0.012, 0.025], [0.32, 0.024, 0.016, 0.025], [0.38, 0.008, 0.006, 0.018]]);
            mesh.paint(Material::Glass);
            mesh.wings(0.05, 0.3, [-0.3, 0.05], [-0.38, -0.22], [0.016, 0.006], 0.0);
        }
        Shape::SurveyGunship => {
            mesh.sealed(|mesh| build_shape(Shape::Gunship, mesh));
            mesh.duct_ring([0.0, 0.0], [0.11, 0.17], 0.49);
        }
        Shape::SurveyHeavyGunship => {
            mesh.sealed(|mesh| build_shape(Shape::HeavyGunship, mesh));
            for y in [-0.26_f32, 0.24] {
                mesh.duct_ring([0.0, y], [0.1, 0.16], 0.235);
            }
        }
        Shape::SurveyTransport => {
            mesh.sealed(|mesh| build_shape(Shape::Transport, mesh));
            for x in [-0.34_f32, 0.34] {
                mesh.duct_ring([x, 0.0], [0.08, 0.12], 0.155);
            }
        }
        Shape::SurveyTransportT2 => mesh.sealed(|mesh| build_shape(Shape::TransportT2, mesh)),
        Shape::SurveyTransportT3 => mesh.sealed(|mesh| build_shape(Shape::TransportT3, mesh)),
        Shape::SurveyChinTurret => mesh.sealed(|mesh| build_shape(Shape::ChinTurret, mesh)),
        Shape::SurveyDorsalTurret => mesh.sealed(|mesh| build_shape(Shape::DorsalTurret, mesh)),
        // The Directorate's factories: whatever they make takes shape inside rings of light.
        Shape::SurveyFactory => {
            mesh.survey_plinth([0.48, 0.46], -0.44);
            mesh.survey_gate(0.0, 0.44, -0.44, 0.78, 0.07);
            mesh.survey_station([-0.36, 0.33], -0.44, 0.07, 0.14);
        }
        Shape::SurveyFactoryT2 => {
            mesh.survey_plinth([0.49, 0.47], -0.44);
            for x in [-0.2_f32, 0.2] {
                mesh.survey_gate(x, 0.44, -0.44, 0.8, 0.06);
            }
            mesh.survey_mast(0.42, -0.44, 0.42, 0.05);
            for x in [-0.4_f32, 0.4] {
                mesh.survey_station([x, -0.3], -0.44, 0.06, 0.13);
            }
        }
        Shape::SurveyFactoryT3 => {
            mesh.survey_plinth([0.49, 0.48], -0.44);
            for (x, rise) in [(-0.3_f32, 0.7), (0.0, 0.88), (0.3, 0.7)] {
                mesh.survey_gate(x, 0.45, -0.44, rise, 0.055);
            }
        }
        Shape::SurveyFactoryT2Support => {
            mesh.survey_plinth([0.48, 0.46], -0.44);
            mesh.survey_gate(0.12, 0.42, -0.44, 0.62, 0.06);
            mesh.survey_station([-0.3, 0.0], -0.44, 0.12, 0.3);
        }
        Shape::SurveyFactoryT3Support => {
            mesh.survey_plinth([0.49, 0.47], -0.44);
            for x in [-0.14_f32, 0.14] {
                mesh.survey_gate(x, 0.42, -0.44, 0.68, 0.055);
            }
            for (x, y) in [(-0.37_f32, -0.3_f32), (0.37, 0.3)] {
                mesh.survey_station([x, y], -0.44, 0.09, 0.24);
            }
        }
        Shape::SurveyAirFactory => {
            mesh.survey_plinth([0.48, 0.48], -0.43);
            mesh.survey_lift_ring(0.34, 0.05, -0.43, true);
            mesh.survey_station([0.36, -0.36], -0.43, 0.07, 0.2);
        }
        Shape::SurveyAirFactoryT2 => {
            mesh.survey_plinth([0.49, 0.49], -0.43);
            mesh.survey_lift_ring(0.34, 0.0, -0.43, true);
            mesh.survey_lift_ring(0.24, 0.22, -0.43, false);
            mesh.paint(Material::Hull);
            mesh.lens([0.0, 0.43], -0.43, [0.22, 0.07], 0.22);
        }
        Shape::SurveyAirFactoryT3 => {
            mesh.survey_plinth([0.49, 0.49], -0.43);
            mesh.survey_lift_ring(0.36, -0.05, -0.43, true);
            mesh.survey_lift_ring(0.27, 0.16, -0.43, false);
            mesh.survey_lift_ring(0.18, 0.34, -0.43, false);
            mesh.survey_mast(-0.44, -0.43, 0.48, 0.05);
        }
        Shape::SurveyAirFactoryT2Support => {
            mesh.survey_plinth([0.48, 0.48], -0.43);
            mesh.survey_lift_ring(0.32, -0.12, -0.43, true);
            mesh.survey_station([-0.38, 0.0], -0.43, 0.09, 0.26);
        }
        Shape::SurveyAirFactoryT3Support => {
            mesh.survey_plinth([0.49, 0.49], -0.43);
            mesh.survey_lift_ring(0.32, -0.05, -0.43, true);
            for x in [-0.38_f32, 0.38] {
                for y in [-0.38_f32, 0.38] {
                    mesh.survey_station([x, y], -0.43, 0.07, 0.2);
                }
            }
        }
        Shape::SurveyNavalFactory => {
            mesh.survey_dock_arms();
            mesh.survey_gate(0.0, 0.43, -0.36, 0.7, 0.07);
        }
        Shape::SurveyNavalFactoryT2 => {
            mesh.survey_dock_arms();
            for x in [-0.22_f32, 0.22] {
                mesh.survey_gate(x, 0.43, -0.36, 0.74, 0.06);
            }
            mesh.survey_mast(0.41, -0.32, 0.45, 0.05);
        }
        Shape::SurveyNavalFactoryT3 => {
            mesh.survey_dock_arms();
            for (x, rise) in [(-0.3_f32, 0.62), (0.0, 0.8), (0.3, 0.62)] {
                mesh.survey_gate(x, 0.43, -0.36, rise, 0.055);
            }
        }
        Shape::SurveyNavalFactoryT2Support => {
            mesh.survey_dock_arms();
            mesh.survey_gate(0.15, 0.43, -0.36, 0.6, 0.06);
            mesh.survey_station([-0.3, 0.41], -0.32, 0.08, 0.22);
        }
        Shape::SurveyNavalFactoryT3Support => {
            mesh.survey_dock_arms();
            for x in [-0.12_f32, 0.12] {
                mesh.survey_gate(x, 0.43, -0.36, 0.64, 0.055);
            }
            for x in [-0.38_f32, 0.38] {
                mesh.survey_station([x, x.signum() * 0.405], -0.32, 0.06, 0.18);
            }
        }
        Shape::SurveyRaiseRing => {
            const SEGMENTS: usize = 20;
            let at = |index: usize, radius: f32, z: f32| {
                let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
                Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
            };
            mesh.paint(Material::Glow);
            for index in 0..SEGMENTS {
                let next = (index + 1) % SEGMENTS;
                let corners = |z: f32| [at(index, 0.45, z), at(next, 0.45, z), at(next, 0.49, z), at(index, 0.49, z)];
                mesh.cuboid(corners(-0.5), corners(0.5));
            }
            mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
                for step in 0..4 {
                    let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
                    let (x, y) = (angle.cos() * 0.47, angle.sin() * 0.47);
                    mesh.paint(Material::Hull);
                    mesh.block([x - 0.03, y - 0.03, -0.5], [x + 0.03, y + 0.03, 0.5]);
                }
            });
        }
        Shape::SurveyExtractor => mesh.survey_extractor(0),
        Shape::SurveyExtractorT2 => mesh.survey_extractor(1),
        Shape::SurveyExtractorT3 => mesh.survey_extractor(2),
        Shape::SurveyGenerator => mesh.survey_generator(0),
        Shape::SurveyGeneratorT2 => mesh.survey_generator(1),
        Shape::SurveyGeneratorT3 => mesh.survey_generator(2),
        Shape::SurveyHeavyTank => {
            // A broad low lens, the gun flowing out of its front, an array face beside it.
            mesh.paint(Material::Hull);
            mesh.lens([0.0, -0.08], -0.07, [0.25, 0.27], 0.2);
            mesh.paint(Material::Panel);
            mesh.prism(&ellipse([0.0, -0.08], [0.25, 0.27], 20), [-0.035, -0.02], [0.985, 0.98]);
            mesh.paint(Material::Glass);
            mesh.block([0.07, 0.13, -0.02], [0.17, 0.165, 0.06]);
            mesh.paint(Material::Hull);
            mesh.body(-0.02, &[[0.1, 0.08, 0.06, 0.04], [0.24, 0.05, 0.045, 0.045]], 10);
            mesh.survey_gun([-0.02, 0.2, 0.045], 0.5, 0.034, &[0.3, 0.37]);
        }
        Shape::Halo => {
            // A flat ring of light, and a short tick on its rim in the team's color, all of which
            // turn about the middle.
            const SEGMENTS: usize = 16;
            const INNER: f32 = 0.43;
            let at = |index: usize, radius: f32, z: f32| {
                let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
                Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
            };
            mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
                mesh.paint(Material::Glow);
                for index in 0..SEGMENTS {
                    let next = (index + 1) % SEGMENTS;
                    let corners = |z: f32| [at(index, INNER, z), at(next, INNER, z), at(next, 0.5, z), at(index, 0.5, z)];
                    mesh.cuboid(corners(-0.3), corners(0.3));
                }
                mesh.paint(Material::Trim);
                mesh.block([-0.035, 0.38, -0.5], [0.035, 0.5, 0.5]);
            });
        }
        Shape::SelectionBox => {
            const THICKNESS: f32 = 0.05;
            let edge = 0.5 - THICKNESS;
            mesh.block([-0.5, -0.5, -0.5], [0.5, -edge, 0.5]);
            mesh.block([-0.5, edge, -0.5], [0.5, 0.5, 0.5]);
            mesh.block([-0.5, -edge, -0.5], [-edge, edge, 0.5]);
            mesh.block([edge, -edge, -0.5], [0.5, edge, 0.5]);
        }
    }
}

/// An ellipse `radius` across and along about `center`, in `sides` points.
fn ellipse(center: [f32; 2], radius: [f32; 2], sides: usize) -> Vec<[f32; 2]> {
    (0..sides)
        .map(|index| {
            let angle = index as f32 / sides as f32 * std::f32::consts::TAU;
            [center[0] + angle.cos() * radius[0], center[1] + angle.sin() * radius[1]]
        })
        .collect()
}

/// A teardrop outline, `half` either side, round at `y[0]` and drawn to a point at `y[1]`.
fn teardrop(half: f32, y: [f32; 2]) -> Vec<[f32; 2]> {
    let round = y[0] + half;
    let mut outline = vec![[0.0, y[1]]];
    for step in 0..=6 {
        let angle = -std::f32::consts::PI * step as f32 / 6.0;
        outline.push([angle.cos() * half, round + angle.sin() * half]);
    }
    outline
}

/// A flat outline `half` either side of the middle and from `y[0]` to `y[1]` along, with its
/// corners rounded to `corner`: the Survey Directorate's sealed slabs.
fn rounded_outline(half: f32, y: [f32; 2], corner: f32) -> Vec<[f32; 2]> {
    let mut outline = Vec::new();
    for (cx, cy, from) in [(half - corner, y[1] - corner, 0.0_f32), (corner - half, y[1] - corner, 90.0), (corner - half, y[0] + corner, 180.0), (half - corner, y[0] + corner, 270.0)] {
        for step in 0..=4 {
            let angle = (from + step as f32 * 22.5).to_radians();
            outline.push([cx + angle.cos() * corner, cy + angle.sin() * corner]);
        }
    }
    outline
}

/// Whether a shape is shaded darker where its parts crowd one another (`Some`), and if so
/// whether it stands on the ground, which crowds its lowest parts too. Markers and effects are
/// not shaded so; aircraft fly and ships float, clear of the ground at the bottom of their box.
const fn occlusion_ground(shape: Shape) -> Option<bool> {
    match shape {
        Shape::Cube
        | Shape::Shell
        | Shape::Round
        | Shape::Missile
        | Shape::Fireball
        | Shape::MuzzleFlash
        | Shape::Smoke
        | Shape::Flare
        | Shape::Wake
        | Shape::Scar
        | Shape::Dome
        | Shape::SelectionRing
        | Shape::SelectionBox
        | Shape::Halo
        | Shape::Beam
        | Shape::Cable => None,
        Shape::Aircraft
        | Shape::Bomber
        | Shape::Gunship
        | Shape::StrategicBomber
        | Shape::AirSuperiority
        | Shape::HeavyGunship
        | Shape::Transport
        | Shape::TransportT2
        | Shape::TransportT3
        | Shape::Scout
        | Shape::SpyPlane
        | Shape::FighterBomber
        | Shape::TorpedoBomber
        | Shape::Frigate
        | Shape::Destroyer
        | Shape::Cruiser
        | Shape::Battleship
        | Shape::Battlecruiser
        | Shape::Submarine
        | Shape::MissileSubmarine
        | Shape::EscortCorvette
        | Shape::TorpedoBoat
        | Shape::NavalTurret
        | Shape::LaserTurret
        | Shape::DeckGun
        | Shape::ShipAntiAir
        | Shape::ShipSam
        | Shape::ChinTurret
        | Shape::DorsalTurret
        | Shape::Gull => Some(false),
        _ => Some(true),
    }
}

/// How far the sides of a box-built land unit's boxes lean in, as a share of their height, so
/// that its hulls, turrets, and housings read as sloped armor rather than as blocks: about 17
/// degrees, well inside `SMOOTH_CREASE_DEGREES`' crisp edges. It costs no triangles.
const ARMOR_SLOPE: f32 = 0.3;
/// The most a leaning box's top is drawn in on each side, as a share of the box, so that thin
/// parts keep a top at least two fifths as wide as their foot.
const SLOPE_INSET_MOST: f32 = 0.3;

/// Whether a shape is drawn in sloped armor (`ARMOR_SLOPE`): the land units built from boxes,
/// their hulls, turrets, and legs. The command rig and field rig keep their own lines.
const fn sloped_armor(shape: Shape) -> bool {
    matches!(
        shape,
        Shape::Bot
            | Shape::BotLegs
            | Shape::HeavyWalkerLegs
            | Shape::GrenadierWalker
            | Shape::HeavyWalker
            | Shape::SiegeWalker
            | Shape::Tank
            | Shape::TankHull
            | Shape::HeavyTank
            | Shape::HeavyTankHull
            | Shape::Artillery
            | Shape::ArtilleryHull
            | Shape::HeavyArtillery
            | Shape::CasemateHull
            | Shape::TruckAntiAir
            | Shape::WheeledHull
            | Shape::FlakTurret
            | Shape::FlakHull
            | Shape::HoverHull
            | Shape::MissileRack
            | Shape::MissileTruck
            | Shape::LandScout
            | Shape::ShieldEmitter
            | Shape::ShieldCarrier
            | Shape::CombatEngineerHull
            | Shape::EngineerHull
    )
}

/// Faces meeting at less than this angle, in degrees, are shaded as one smooth surface, so that
/// round parts look round; sharper edges stay crisp: a box's corners, a bevel's 45 degrees, and
/// the rim of a cylinder's cap. Until 2026-11-23 every face was shaded flat, which made every
/// unit look cut from facets.
const SMOOTH_CREASE_DEGREES: f32 = 40.0;
/// Round parts asked for at least `ROUND_SIDES_LEAST` sides, and as wide as `ROUND_SIDES_RADIUS`
/// or wider, in shares of the shape's box, are drawn with twice as many, up to
/// `ROUND_SIDES_MOST`, so that their outlines look round too. Narrower parts, such as barrels and
/// bollards, are too small for their outline to show, and smooth shading is enough. Parts of
/// fewer sides, such as boulders, are faceted on purpose and keep theirs.
const ROUND_SIDES_LEAST: usize = 6;
const ROUND_SIDES_RADIUS: f32 = 0.06;
const ROUND_SIDES_MOST: usize = 24;

/// How many sides a round part of `radius` asked for with `sides` is drawn with
/// (`ROUND_SIDES_LEAST`).
fn round_sides(sides: usize, radius: f32) -> usize {
    if sides < ROUND_SIDES_LEAST || radius < ROUND_SIDES_RADIUS {
        return sides;
    }
    let doubled = if sides * 2 < ROUND_SIDES_MOST { sides * 2 } else { ROUND_SIDES_MOST };
    if doubled > sides { doubled } else { sides }
}

/// Shades faces that meet at a shallow angle as one smooth surface (`SMOOTH_CREASE_DEGREES`):
/// each vertex from `first` on takes the mean of the normals of the faces at its point that lie
/// within the crease of its own face, among parts that move alike.
fn smooth_normals(vertices: &mut [MeshVertex], first: usize) {
    let crease = SMOOTH_CREASE_DEGREES.to_radians().cos();
    let quantize = |value: f32| (value * 8192.0).round() as i32;
    let motion_bits = |material: u32| material & !(motion::MATERIAL_MASK | (0xff << motion::OPENNESS_SHIFT));
    let key = |vertex: &MeshVertex| (vertex.position.map(quantize), vertex.pivot.map(quantize), motion_bits(vertex.material));
    let mut groups: std::collections::BTreeMap<_, Vec<usize>> = std::collections::BTreeMap::new();
    for (index, vertex) in vertices.iter().enumerate().skip(first) {
        groups.entry(key(vertex)).or_default().push(index);
    }
    let faces: Vec<Vec3> = vertices.iter().map(|vertex| Vec3::from(vertex.normal)).collect();
    for members in groups.values().filter(|members| members.len() > 1) {
        for &index in members {
            let own = faces[index];
            let sum: Vec3 = members.iter().map(|&other| faces[other]).filter(|normal| normal.dot(own) >= crease).sum();
            vertices[index].normal = sum.try_normalize().unwrap_or(own).to_array();
        }
    }
}

/// The longest a side of a four-sided face may be, in shares of the shape's box, before the
/// face is cut into a grid for its shading.
const SUBDIVIDE_EDGE: f32 = 0.25;

/// Cells along each side of the grid a shape is sampled into for shading where parts meet.
const OPENNESS_CELLS: usize = 40;
/// How far, in shares of the shape's box, a vertex looks for parts crowding it.
const OPENNESS_REACH: f32 = 0.3;
/// How dark the most crowded vertex gets, as a share of its light.
const OPENNESS_FLOOR: f32 = 0.2;
/// How much darker the foot of a grounded shape is than its top.
const OPENNESS_FOOT: f32 = 0.22;

/// Works out how open each vertex of one shape is to the sky, from `first_vertex` on, and
/// keeps it in the top byte of its material: the shape's surfaces are marked in a grid, and
/// from each vertex a fan of rays over its side of the surface looks for them nearby. A
/// vertex in a corner, under an overhang, or by the ground sees less sky, and is shaded darker.
fn bake_openness(vertices: &mut [MeshVertex], first_vertex: usize, indices: &[u32], grounded: bool) {
    let cells = OPENNESS_CELLS;
    let cell = 1.0 / cells as f32;
    let index_of = |point: Vec3| -> Option<usize> {
        let at = ((point + Vec3::splat(0.5)) / cell).floor();
        if at.min_element() < 0.0 || at.max_element() >= cells as f32 {
            return None;
        }
        Some((at.z as usize * cells + at.y as usize) * cells + at.x as usize)
    };
    let mut solid = vec![false; cells * cells * cells];
    for triangle in indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|corner| Vec3::from(vertices[triangle[corner] as usize].position));
        let longest = (b - a).length().max((c - a).length()).max((c - b).length());
        let steps = ((longest / (cell * 0.5)).ceil() as usize).max(1);
        for i in 0..=steps {
            for j in 0..=steps - i {
                let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                if let Some(at) = index_of(a + (b - a) * u + (c - a) * v) {
                    solid[at] = true;
                }
            }
        }
    }
    // A fixed fan of directions spread evenly over the hemisphere about +Z, low ones as many
    // as high, so that walls close by count: exaggerated, for a stylized look, beside light
    // from the sky, which falls mostly from overhead.
    const RAYS: usize = 32;
    let fan: Vec<Vec3> = (0..RAYS)
        .map(|index| {
            let height = (index as f32 + 0.5) / RAYS as f32;
            let around = index as f32 * 2.399_963;
            let spread = (1.0 - height * height).sqrt();
            Vec3::new(around.cos() * spread, around.sin() * spread, height)
        })
        .collect();
    let steps = (OPENNESS_REACH / cell).ceil() as usize;
    let mut done = std::collections::HashSet::new();
    for &index in indices {
        let index = index as usize;
        if index < first_vertex || !done.insert(index) {
            continue;
        }
        let vertex = vertices[index];
        let (normal, position) = (Vec3::from(vertex.normal), Vec3::from(vertex.position));
        if normal.length_squared() < 0.5 {
            continue;
        }
        // Turn the fan from +Z to the normal.
        let helper = if normal.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
        let side = helper.cross(normal).normalize();
        let other = normal.cross(side);
        let start = position + normal * cell * 1.5;
        let mut blocked = 0.0;
        for direction in &fan {
            let ray = side * direction.x + other * direction.y + normal * direction.z;
            for step in 0..steps {
                let point = start + ray * (step as f32 * cell);
                let hit = if grounded && point.z < -0.5 { true } else { index_of(point).is_some_and(|at| solid[at]) };
                if hit {
                    // Nearer parts crowd it more.
                    blocked += 1.0 - step as f32 / steps as f32 * 0.5;
                    break;
                }
            }
        }
        let mut openness = 1.0 - (blocked / RAYS as f32) * (1.0 - OPENNESS_FLOOR);
        // What stands on the ground darkens a little towards its foot, which grounds it.
        if grounded {
            openness *= 1.0 - OPENNESS_FOOT * (0.5 - position.z).clamp(0.0, 1.0);
        }
        let byte = (openness.clamp(0.0, 1.0) * 255.0).round() as u32;
        vertices[index].material = (vertex.material & !(0xff << motion::OPENNESS_SHIFT)) | (byte << motion::OPENNESS_SHIFT);
    }
}

/// Every shape, in one vertex and index buffer.
pub struct MeshSet {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
    /// The indices belonging to each shape, in the order of `Shape::ALL`.
    pub ranges: Vec<std::ops::Range<u32>>,
    /// The indices of each shape's far model, in the same order: a few boxes of its bulk and
    /// colors, drawn in its place once it is small on screen (`far_model`). A shape too simple to
    /// gain from one has its own indices here.
    pub far_ranges: Vec<std::ops::Range<u32>>,
    /// The indices of each shape's middle-distance model, in the same order: the whole shape
    /// but for its fine parts (`mid_model`), drawn once those would be a pixel or two across. A
    /// shape with no fine parts has its own indices here.
    pub mid_ranges: Vec<std::ops::Range<u32>>,
}

impl MeshSet {
    pub fn build() -> Self {
        let mut mesh = MeshBuilder::default();
        let mut ranges = Vec::with_capacity(Shape::COUNT);
        for shape in Shape::ALL {
            let start = mesh.indices.len() as u32;
            mesh.paint(Material::Trim);
            mesh.motion = 0;
            mesh.pivot = Vec3::ZERO;
            let first_vertex = mesh.vertices.len();
            mesh.subdivide = occlusion_ground(shape).is_some();
            mesh.slope = if sloped_armor(shape) {
                ARMOR_SLOPE
            } else {
                0.0
            };
            mesh.barrel_pivot = None;
            mesh.weapon = 0;
            build_shape(shape, &mut mesh);
            smooth_normals(&mut mesh.vertices, first_vertex);
            for vertex in &mut mesh.vertices[first_vertex..] {
                vertex.material |= shape.wear() << motion::WEAR_SHIFT;
            }
            let end = mesh.indices.len() as u32;
            if let Some(grounded) = occlusion_ground(shape) {
                bake_openness(&mut mesh.vertices, first_vertex, &mesh.indices[start as usize..end as usize], grounded);
            }
            ranges.push(start..end);
        }
        // Far models are plain: upright boxes, lit as open to the sky, with nothing moving.
        mesh.motion = 0;
        mesh.pivot = Vec3::ZERO;
        mesh.subdivide = false;
        mesh.slope = 0.0;
        let far_ranges = ranges
            .iter()
            .map(|range| {
                let model = far_model(&mesh.vertices, &mesh.indices[range.start as usize..range.end as usize], FAR_CELLS);
                let start = mesh.indices.len() as u32;
                // Only where it saves most of the work.
                if model.triangles() * FAR_SAVING > (range.end - range.start) / 3 {
                    return range.clone();
                }
                model.add_to(&mut mesh);
                start..mesh.indices.len() as u32
            })
            .collect();
        let mid_ranges = ranges
            .iter()
            .map(|range| {
                let kept = mid_model(&mesh.vertices, &mesh.indices[range.start as usize..range.end as usize]);
                if kept.len() == (range.end - range.start) as usize {
                    return range.clone();
                }
                let start = mesh.indices.len() as u32;
                mesh.indices.extend(kept);
                start..mesh.indices.len() as u32
            })
            .collect();
        Self { vertices: mesh.vertices, indices: mesh.indices, ranges, far_ranges, mid_ranges }
    }
}

/// The longest side, as a share of the shape's box, of a part counted as fine detail: an
/// aerial, a bolt head, a hatch handle, a lamp. At the middle distance (`LOD_MID_RATIO` in
/// the pipeline) a shape is a few dozen pixels across, so such a part is a pixel or two.
pub const FINE_PART: f32 = 0.07;

/// A shape's indices without its fine parts (`FINE_PART`): each part is a run of triangles
/// sharing vertices, as every builder call makes one, and those whose whole extent is small
/// are left out. Team colors, glowing parts, and muzzle flashes always stay, as they carry
/// who owns a unit and what it is doing even when small.
fn mid_model(vertices: &[MeshVertex], indices: &[u32]) -> Vec<u32> {
    let Some(&lowest) = indices.iter().min() else {
        return Vec::new();
    };
    let highest = *indices.iter().max().expect("not empty") as usize;
    let base = lowest as usize;
    // Parts as sets of joined vertices.
    let mut parent: Vec<usize> = (0..=highest - base).collect();
    fn root(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    for triangle in indices.as_chunks::<3>().0 {
        let a = root(&mut parent, triangle[0] as usize - base);
        for &other in &triangle[1..] {
            let b = root(&mut parent, other as usize - base);
            parent[b] = a;
        }
    }
    let mut bounds: std::collections::BTreeMap<usize, (Vec3, Vec3, bool)> = std::collections::BTreeMap::new();
    for &index in indices {
        let part = root(&mut parent, index as usize - base);
        let vertex = &vertices[index as usize];
        let at = Vec3::from(vertex.position);
        let kind = vertex.material & motion::MATERIAL_MASK;
        let always = kind == Material::Trim as u32 || kind == Material::Glow as u32 || kind == Material::Fire as u32 || vertex.material & motion::FLASH != 0;
        let entry = bounds.entry(part).or_insert((at, at, false));
        entry.0 = entry.0.min(at);
        entry.1 = entry.1.max(at);
        entry.2 |= always;
    }
    let (low, high) = bounds.values().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(low, high), (min, max, _)| (low.min(*min), high.max(*max)));
    let fine = (high - low).max_element() * FINE_PART;
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|triangle| {
            let (min, max, always) = bounds[&root(&mut parent, triangle[0] as usize - base)];
            always || (max - min).max_element() >= fine
        })
        .flatten()
        .copied()
        .collect()
}

/// Every shape's muzzles, in the order of `Shape::ALL`, worked out once from the models.
static MUZZLES: std::sync::OnceLock<Vec<Vec<Muzzle>>> = std::sync::OnceLock::new();

/// Where shots leave a shape: its guns' muzzles and its launchers' mouths, in its own box, in
/// the order they are modeled. Empty for a shape that fires nothing.
pub fn muzzles(shape: Shape) -> &'static [Muzzle] {
    let all = MUZZLES.get_or_init(|| {
        Shape::ALL
            .into_iter()
            .map(|shape| {
                let mut mesh = MeshBuilder::default();
                build_shape(shape, &mut mesh);
                mesh.muzzles
            })
            .collect()
    });
    &all[shape as usize]
}

/// How many cells a side a shape is cut into, seen from above, for its far model: each cell
/// that the shape covers becomes one box.
const FAR_CELLS: usize = 3;
/// Where a laser turret's lens is, forward of its middle and above its foot, in its box: the
/// beam is drawn leaving it from here.
pub(super) const LASER_LENS: [f32; 2] = [0.2125, 0.09];

/// Where each of a ship's tactical missile defense mounts stands in its shape's box: one for
/// each mount the ship's blueprint gives it, since every mount is the same and a ship with two
/// stops missiles twice as often as a ship with one.
pub(super) const fn missile_defense_mounts(shape: Shape) -> &'static [[f32; 3]] {
    match shape {
        Shape::Cruiser | Shape::SurveyCruiser => &[[-0.05, -0.165, 0.0], [0.05, -0.165, 0.0]],
        Shape::Battleship | Shape::SurveyBattleship => &[[-0.05, -0.135, 0.08], [0.05, -0.135, 0.08]],
        Shape::Battlecruiser | Shape::SurveyBattlecruiser => &[[0.0, -0.11, 0.03]],
        _ => &[],
    }
}

/// How wide the tactical missile defense's dome is, in world units, on every ship that carries
/// one: each ship's shape divides it by the length it is drawn at.
const MISSILE_DEFENSE_WIDTH: f32 = 4.6;
/// How large the anti-air gun is drawn on a ship, as the side of its box in world units: about
/// half the turret's own size on land, and the same on every ship that carries one.
pub(super) const SHIP_ANTI_AIR_SIZE: f32 = 10.0;
/// And the SAM rack a ship carries, the same way.
pub(super) const SHIP_SAM_SIZE: f32 = 10.0;
/// How large a ship's anti-air gun or SAM rack is drawn in its own box, `Shape::ShipAntiAir`
/// or `Shape::ShipSam`: a little under the land structure's, to keep inside the box.
pub(super) const SHIP_MOUNT_SHARE: f32 = 0.85;

/// A far model is only made for a shape with at least this many times its triangles.
const FAR_SAVING: u32 = 3;
/// A cell is part of the far model if the shape covers this share of it, seen from above.
const FAR_COVER: f32 = 0.25;
/// Half the width of the speck at a far model's middle that grows into its dot.
const FAR_DOT_SPECK: f32 = 1.0e-4;

/// One box of a far model: its corners, and what its top is painted with (a material, with
/// `motion::PULSE` if it glows only at work).
struct FarBox {
    min: [f32; 3],
    max: [f32; 3],
    top: u32,
}

/// A shape's far model: its boxes, and how high the shape's top is.
struct FarModel {
    boxes: Vec<FarBox>,
    top: f32,
}

impl FarModel {
    fn triangles(&self) -> u32 {
        self.boxes.len() as u32 * 10 + 2
    }

    fn add_to(&self, mesh: &mut MeshBuilder) {
        for part in &self.boxes {
            let corners = |z: f32| [Vec3::new(part.min[0], part.min[1], z), Vec3::new(part.max[0], part.min[1], z), Vec3::new(part.max[0], part.max[1], z), Vec3::new(part.min[0], part.max[1], z)];
            let (bottom, top) = (corners(part.min[2]), corners(part.max[2]));
            let center = (Vec3::from(part.min) + Vec3::from(part.max)) * 0.5;
            // Its sides are the body's color, and its top what the shape mostly shows there.
            // Nothing sees it from below.
            mesh.paint(Material::Hull);
            mesh.motion = 0;
            for index in 0..4 {
                let next = (index + 1) % 4;
                mesh.face(&[bottom[index], bottom[next], top[next], top[index]], center);
            }
            mesh.paint(material_of(part.top & motion::MATERIAL_MASK));
            mesh.motion = part.top & motion::PULSE;
            mesh.face(&top, center);
        }
        // As a shape turns into its dot, each vertex goes to the dot's corner on its side of the
        // middle, so the boxes alone may not fill it. This speck does: unseen at the middle of
        // the shape, with a corner on every side, it grows into the whole dot.
        mesh.paint(Material::Trim);
        mesh.motion = 0;
        let speck = FAR_DOT_SPECK;
        let corners = [Vec3::new(-speck, -speck, self.top), Vec3::new(speck, -speck, self.top), Vec3::new(speck, speck, self.top), Vec3::new(-speck, speck, self.top)];
        mesh.face(&corners, Vec3::new(0.0, 0.0, self.top - 1.0));
    }
}

fn material_of(bits: u32) -> Material {
    match bits {
        1 => Material::Hull,
        2 => Material::Metal,
        3 => Material::Glow,
        4 => Material::Panel,
        5 => Material::Glass,
        6 => Material::Fire,
        _ => Material::Trim,
    }
}

/// Works out a shape's far model from its triangles: seen from above, the shape is cut into
/// `cells` by `cells` cells, and each one it covers enough of becomes a box as high as the
/// shape's top is there on average, painted on top with what shows most there. So a far model
/// keeps the shape's outline, bulk, and colors, at a few dozen triangles. Muzzle flashes, which
/// show only for a moment, are left out.
fn far_model(vertices: &[MeshVertex], indices: &[u32], cells: usize) -> FarModel {
    const MATERIALS: usize = Material::Fire as usize + 1;
    let cells = cells.max(1);
    let kept = || indices.as_chunks::<3>().0.iter().filter(|triangle| triangle.iter().all(|&index| vertices[index as usize].material & motion::FLASH == 0));
    let triangles: Vec<[Vec3; 3]> = kept().map(|triangle| triangle.map(|corner| Vec3::from(vertices[corner as usize].position))).collect();
    let kinds: Vec<u32> = kept().map(|triangle| vertices[triangle[0] as usize].material & (motion::MATERIAL_MASK | motion::PULSE)).collect();
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for point in triangles.iter().flatten() {
        low = low.min(*point);
        high = high.max(*point);
    }
    if triangles.is_empty() {
        return FarModel { boxes: Vec::new(), top: 0.0 };
    }
    let size = (high - low).max(Vec3::splat(1.0e-3));
    let cell_of = |point: Vec3| {
        let along = |value: f32, from: f32, span: f32| (((value - from) / span * cells as f32) as usize).min(cells - 1);
        along(point.y, low.y, size.y) * cells + along(point.x, low.x, size.x)
    };
    // What shows from above in each cell: how much, how high, and of which material.
    let mut cover = vec![0.0_f32; cells * cells];
    let mut height = vec![0.0_f32; cells * cells];
    let mut shown = vec![[[0.0_f32; 2]; MATERIALS]; cells * cells];
    const STEPS: usize = 8;
    for (corners, kind) in triangles.iter().zip(&kinds) {
        let facing = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        // Twice its area as seen from above, and only if it faces up.
        if facing.z <= 1.0e-7 {
            continue;
        }
        let samples = STEPS * (STEPS + 1) / 2;
        let share = facing.z * 0.5 / samples as f32;
        for row in 0..STEPS {
            for column in 0..STEPS - row {
                // The middles of a triangle of smaller triangles.
                let (u, v) = ((column as f32 + 1.0 / 3.0) / STEPS as f32, (row as f32 + 1.0 / 3.0) / STEPS as f32);
                let point = corners[0] + (corners[1] - corners[0]) * u + (corners[2] - corners[0]) * v;
                let cell = cell_of(point);
                cover[cell] += share;
                height[cell] += share * point.z;
                let material = ((kind & motion::MATERIAL_MASK) as usize).min(MATERIALS - 1);
                shown[cell][material][usize::from(kind & motion::PULSE != 0)] += share;
            }
        }
    }
    let cell_area = size.x * size.y / (cells * cells) as f32;
    let mut boxes = Vec::new();
    for cell in 0..cells * cells {
        if cover[cell] < cell_area * FAR_COVER {
            continue;
        }
        let (column, row) = (cell % cells, cell / cells);
        let edge = |index: usize, from: f32, span: f32| from + span * index as f32 / cells as f32;
        let top = (height[cell] / cover[cell]).max(low.z + size.z * 0.05);
        let mut most = (0_u32, 0.0_f32);
        for (material, by_pulse) in shown[cell].iter().enumerate() {
            for (pulsing, &area) in by_pulse.iter().enumerate() {
                if area > most.1 {
                    most = (material as u32 | if pulsing == 1 { motion::PULSE } else { 0 }, area);
                }
            }
        }
        boxes.push(FarBox { min: [edge(column, low.x, size.x), edge(row, low.y, size.y), low.z], max: [edge(column + 1, low.x, size.x), edge(row + 1, low.y, size.y), top], top: most.0 });
    }
    // A shape too thin to cover any cell is one box, all of it.
    if boxes.is_empty() {
        boxes.push(FarBox { min: low.to_array(), max: (low + size).to_array(), top: kinds.first().copied().unwrap_or(0) });
    }
    FarModel { boxes, top: high.z }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn shape_vertices(set: &MeshSet, shape: usize) -> Vec<MeshVertex> {
        set.indices[set.ranges[shape].start as usize..set.ranges[shape].end as usize]
            .iter()
            .map(|&index| set.vertices[index as usize])
            .collect()
    }

    /// A Directorate generator and extractor of the same tier never look alike: the generator's
    /// light rises to a crown high over its disc, and the extractor's stays low, in its bore and
    /// the rings round its spindle (Cody, 2026-12-11).
    #[test]
    fn directorate_generators_glow_high_and_extractors_low() {
        let set = MeshSet::build();
        let highest_glow = |shape: Shape| {
            shape_vertices(&set, shape as usize).iter().filter(|vertex| vertex.material & 0xff == Material::Glow as u32).map(|vertex| vertex.position[2]).fold(f32::MIN, f32::max)
        };
        for (extractor, generator) in [
            (Shape::SurveyExtractor, Shape::SurveyGenerator),
            (Shape::SurveyExtractorT2, Shape::SurveyGeneratorT2),
            (Shape::SurveyExtractorT3, Shape::SurveyGeneratorT3),
        ] {
            assert!(highest_glow(generator) > 0.4, "{generator:?}'s crown is lit");
            assert!(highest_glow(extractor) < 0.15, "{extractor:?}'s light stays low");
        }
        for (shared, own) in [(Shape::Extractor, Shape::SurveyExtractor), (Shape::GeneratorT3, Shape::SurveyGeneratorT3)] {
            assert_eq!(shared.survey_shape(), own);
        }
    }

    #[test]
    fn every_shape_exists_and_fits_in_its_box() {
        let set = MeshSet::build();
        assert_eq!(set.ranges.len(), Shape::COUNT);
        for (index, shape) in Shape::ALL.iter().enumerate() {
            let vertices = shape_vertices(&set, index);
            assert!(!vertices.is_empty(), "{shape:?} is empty");
            for vertex in vertices {
                for value in vertex.position {
                    assert!(value.abs() <= 0.5001, "{shape:?} leaves its box at {value}");
                }
            }
        }
    }

    #[test]
    fn triangles_face_the_way_their_normals_say() {
        let set = MeshSet::build();
        for triangle in set.indices.chunks(3) {
            let at = |i: usize| Vec3::from(set.vertices[triangle[i] as usize].position);
            let facing = (at(1) - at(0)).cross(at(2) - at(0));
            let normal = Vec3::from(set.vertices[triangle[0] as usize].normal);
            assert!(facing.dot(normal) >= -1e-5, "triangle {triangle:?} faces against its normal");
        }
    }

    #[test]
    fn no_two_shapes_are_the_same() {
        let set = MeshSet::build();
        for first in 0..Shape::COUNT {
            for second in first + 1..Shape::COUNT {
                assert_ne!(shape_vertices(&set, first), shape_vertices(&set, second), "{:?} and {:?} match", Shape::ALL[first], Shape::ALL[second]);
            }
        }
    }

    /// Every muzzle is in its shape's box, and a barrel's is out along it from the pivot it is
    /// raised about, forward and no more than a little below level, so that raising it to aim
    /// swings its tip up and round where it fires from.
    #[test]
    fn every_muzzle_is_at_the_tip_of_its_barrel() {
        for shape in Shape::ALL {
            for muzzle in muzzles(shape) {
                assert!(
                    muzzle.at.iter().all(|axis| axis.abs() <= 0.5 + 1e-4),
                    "{shape:?}'s muzzle {:?} leaves its box",
                    muzzle.at
                );
                if muzzle.hinge == muzzle.at {
                    continue;
                }
                let (along, up) = (
                    muzzle.at[1] - muzzle.hinge[1],
                    muzzle.at[2] - muzzle.hinge[2],
                );
                assert!(
                    along > 0.0,
                    "{shape:?}'s muzzle {:?} is not ahead of its pivot {:?}",
                    muzzle.at,
                    muzzle.hinge
                );
                assert!(
                    up > -0.2 * along,
                    "{shape:?}'s barrel points down from {:?} to {:?}",
                    muzzle.hinge,
                    muzzle.at
                );
                // Raised to its own pitch, as the shader raises it, it stays where it is.
                let raised = muzzle.raised(0.0);
                assert!((0..3).all(|axis| (raised[axis] - muzzle.at[axis]).abs() < 1e-5));
            }
        }
    }

    /// Instances are batched by `shape as usize`, in the order of `Shape::ALL`.
    #[test]
    fn all_shapes_are_listed_in_order() {
        for (index, shape) in Shape::ALL.iter().enumerate() {
            assert_eq!(*shape as usize, index, "{shape:?} is out of place in Shape::ALL");
        }
    }

    /// Which materials a shape uses, for tests elsewhere.
    pub fn materials(set: &MeshSet, shape: Shape) -> Vec<Material> {
        let mut found = Vec::new();
        for vertex in shape_vertices(set, shape as usize) {
            let material = Material::ALL[(vertex.material & motion::MATERIAL_MASK) as usize];
            if !found.contains(&material) {
                found.push(material);
            }
        }
        found
    }

    /// The side of a `view`, in pixels.
    pub const VIEW_SIDE: usize = 96;

    /// A shape drawn as the camera sees it, looking north and tilted down by `pitch` degrees
    /// (90 is straight down), without perspective: each pixel holds the material nearest the
    /// eye there, if any. `parts` are drawn together, as a unit's base and the part on it are,
    /// each turned by its angle in radians about the vertical, then moved by its offset in
    /// shares of the box. The view spans -0.8 to 0.8 of the shape's box either way, so that
    /// nothing tilted leaves it.
    pub fn view(
        set: &MeshSet,
        parts: &[(Shape, f32, [f32; 3], f32)],
        pitch: f32,
    ) -> Vec<Option<Material>> {
        let (sin, cos) = pitch.to_radians().sin_cos();
        let mut depth = vec![f32::MAX; VIEW_SIDE * VIEW_SIDE];
        let mut seen = vec![None; VIEW_SIDE * VIEW_SIDE];
        let span = 0.8_f32;
        for &(shape, turn, [dx, dy, dz], scale) in parts {
            let (turn_sin, turn_cos) = turn.sin_cos();
            let range = set.ranges[shape as usize].clone();
            for triangle in set.indices[range.start as usize..range.end as usize].chunks(3) {
                let corners: Vec<(f32, f32, f32)> = triangle
                    .iter()
                    .map(|&index| {
                        let [x, y, z] = set.vertices[index as usize]
                            .position
                            .map(|axis| axis * scale);
                        let (x, y) = (
                            x * turn_cos - y * turn_sin + dx,
                            x * turn_sin + y * turn_cos + dy,
                        );
                        let z = z + dz;
                        // Screen right is +X, screen up is north and up tilted, depth runs away from the eye.
                        let (up, away) = (y * sin + z * cos, y * cos - z * sin);
                        (((x + span) / (2.0 * span)) * VIEW_SIDE as f32, ((span - up) / (2.0 * span)) * VIEW_SIDE as f32, away)
                    })
                    .collect();
                let material = Material::ALL[(set.vertices[triangle[0] as usize].material & motion::MATERIAL_MASK) as usize];
                let (a, b, c) = (corners[0], corners[1], corners[2]);
                let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
                if area.abs() < 1e-9 {
                    continue;
                }
                let (left, right) = (a.0.min(b.0).min(c.0).floor().max(0.0) as usize, (a.0.max(b.0).max(c.0).ceil() as usize).min(VIEW_SIDE - 1));
                let (top, bottom) = (a.1.min(b.1).min(c.1).floor().max(0.0) as usize, (a.1.max(b.1).max(c.1).ceil() as usize).min(VIEW_SIDE - 1));
                for py in top..=bottom {
                    for px in left..=right {
                        let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                        let w0 = ((b.0 - x) * (c.1 - y) - (c.0 - x) * (b.1 - y)) / area;
                        let w1 = ((c.0 - x) * (a.1 - y) - (a.0 - x) * (c.1 - y)) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let away = w0 * a.2 + w1 * b.2 + w2 * c.2;
                        let at = py * VIEW_SIDE + px;
                        if away < depth[at] {
                            depth[at] = away;
                            seen[at] = Some(material);
                        }
                    }
                }
            }
        }
        seen
    }

    /// The most triangles one shape may have, so that a crowd of units stays cheap to draw. Raised
    /// from 1,200 on 2026-11-23, when round parts were given more sides.
    const TRIANGLE_BUDGET: u32 = 1_600;

    #[test]
    fn every_shape_keeps_to_its_triangle_budget() {
        let set = MeshSet::build();
        for shape in Shape::ALL {
            let triangles = (set.ranges[shape as usize].end - set.ranges[shape as usize].start) / 3;
            assert!(triangles <= TRIANGLE_BUDGET, "{shape:?} has {triangles} triangles, over {TRIANGLE_BUDGET}");
        }
    }

    #[test]
    fn every_vertex_has_a_known_material() {
        let set = MeshSet::build();
        assert!(set.vertices.iter().all(|vertex| vertex.material & motion::MATERIAL_MASK <= Material::Fire as u32));
    }

    /// Only glowing parts flash or pulse, and a flash never shows until a gun fires.
    #[test]
    fn flashes_and_pulses_are_glowing_parts() {
        let set = MeshSet::build();
        for vertex in &set.vertices {
            if vertex.material & (motion::FLASH | motion::PULSE) != 0 {
                assert_eq!(vertex.material & motion::MATERIAL_MASK, Material::Glow as u32);
            }
        }
        let walking: Vec<_> = Shape::ALL.into_iter().filter(|shape| shape.walks()).collect();
        for (index, shape) in Shape::ALL.into_iter().enumerate() {
            // Legs swing as a unit walks; anything else that moves, spinning or rocking, does so
            // at its spin rate, and nothing moves without one or the other to drive it.
            let swings = shape_vertices(&set, index).iter().any(|vertex| vertex.material & motion::SWING != 0);
            let spins = shape_vertices(&set, index).iter().any(|vertex| vertex.material & (motion::SPIN | motion::SLIDE) != 0);
            if walking.contains(&shape) {
                assert!(swings, "{shape:?} walks, so its legs swing");
            } else {
                assert_eq!(spins || swings, shape.spin_rate().is_some(), "{shape:?} moves only if it has a spin rate");
            }
        }
    }

    #[test]
    fn units_cast_shadows_but_markers_and_domes_do_not() {
        for shape in [Shape::Commander, Shape::Tank, Shape::Factory, Shape::Battleship, Shape::Gunship, Shape::Tree, Shape::Cube] {
            assert!(shape.casts_shadow(), "{shape:?} should cast a shadow");
        }
        for shape in [Shape::Dome, Shape::SelectionRing, Shape::SelectionBox, Shape::Shell] {
            assert!(!shape.casts_shadow(), "{shape:?} should not cast a shadow");
        }
    }

    fn far_vertices(set: &MeshSet, shape: usize) -> Vec<MeshVertex> {
        set.indices[set.far_ranges[shape].start as usize..set.far_ranges[shape].end as usize].iter().map(|&index| set.vertices[index as usize]).collect()
    }

    /// A far model is there to save work, so each is a small fraction of its shape, and the
    /// shapes that fill armies and bases all have one.
    #[test]
    fn the_shader_walks_as_the_legs_are_built() {
        let shader = include_str!("shaders.wgsl");
        assert!(shader.contains(&format!("const SWING_ANGLE: f32 = {SWING_ANGLE};")));
        assert!(shader.contains(&format!("const FOOT_LIFT: f32 = {FOOT_LIFT};")));
        assert!(shader.contains(&format!("const TREAD_LINKS: f32 = {:.1};", crate::render::ride::LINKS)));
        assert!(shader.contains(&format!("const TREAD: u32 = {}u;", motion::TREAD)));
        assert!(shader.contains(&format!("const SWAY: u32 = {}u;", motion::SWAY)));
        assert!(shader.contains(&format!("const SLIDE: u32 = {}u;", motion::SLIDE)));
        assert!(shader.contains(&format!("const WEAR_SHIFT: u32 = {}u;", motion::WEAR_SHIFT)));
        assert!(shader.contains(&format!("const MARKS_MOBILE: u32 = {}u;", super::super::instances::MARKS_MOBILE)));
        assert!(shader.contains(&format!("const MARKS_HEALTH_SHIFT: u32 = {}u;", super::super::instances::MARKS_HEALTH_SHIFT)));
        for (name, value) in [("NONE", wear::NONE), ("GROUND", wear::GROUND), ("SEA", wear::SEA), ("SEAMS", wear::SEAMS)] {
            assert!(shader.contains(&format!("const WEAR_{name}: u32 = {value}u;")), "WEAR_{name}");
        }
    }

    #[test]
    fn leg_lengths_match_the_legs() {
        let set = MeshSet::build();
        for shape in Shape::ALL.into_iter().filter(|shape| shape.walks()) {
            let range = &set.ranges[shape as usize];
            let legs: Vec<&MeshVertex> = set.indices[range.start as usize..range.end as usize].iter().map(|&index| &set.vertices[index as usize]).filter(|vertex| vertex.material & motion::SWING != 0).collect();
            let hip = legs.iter().map(|vertex| vertex.pivot[2]).fold(f32::MIN, f32::max);
            let sole = legs.iter().map(|vertex| vertex.position[2]).fold(f32::MAX, f32::min);
            assert!((hip - sole - shape.leg_length()).abs() < 0.02, "{shape:?}: legs {} long, said {}", hip - sole, shape.leg_length());
        }
    }

    #[test]
    fn mid_models_drop_only_small_plain_parts() {
        let set = MeshSet::build();
        assert_eq!(set.mid_ranges.len(), Shape::COUNT);
        let triangles = |range: &std::ops::Range<u32>| -> Vec<[u32; 3]> { set.indices[range.start as usize..range.end as usize].as_chunks::<3>().0.to_vec() };
        let (mut full_total, mut mid_total, mut with_one) = (0, 0, 0);
        for (index, shape) in Shape::ALL.iter().enumerate() {
            let (full, mid) = (triangles(&set.ranges[index]), triangles(&set.mid_ranges[index]));
            full_total += full.len();
            mid_total += mid.len();
            if set.mid_ranges[index] == set.ranges[index] {
                continue;
            }
            with_one += 1;
            assert!(mid.len() < full.len(), "{shape:?}'s mid model is no smaller");
            assert!(mid.iter().all(|triangle| full.contains(triangle)), "{shape:?}'s mid model has triangles of its own");
            for triangle in full.iter().filter(|triangle| !mid.contains(triangle)) {
                let vertex = &set.vertices[triangle[0] as usize];
                let kind = vertex.material & motion::MATERIAL_MASK;
                assert!(kind != Material::Trim as u32 && kind != Material::Glow as u32, "{shape:?}'s mid model drops team color or glow");
                assert!(vertex.material & motion::FLASH == 0, "{shape:?}'s mid model drops a muzzle flash");
            }
            // Never the bulk of a shape: a mid model is the same silhouette.
            assert!(mid.len() * 4 >= full.len(), "{shape:?}'s mid model keeps only {} of {} triangles", mid.len(), full.len());
        }
        eprintln!("mid models: {with_one} shapes, {mid_total} of {full_total} triangles");
        assert!(with_one * 3 > Shape::COUNT, "only {with_one} shapes have mid models");
    }

    #[test]
    fn far_models_are_a_fraction_of_their_shapes() {
        let set = MeshSet::build();
        assert_eq!(set.far_ranges.len(), Shape::COUNT);
        let most = (FAR_CELLS * FAR_CELLS * 10 + 2) as u32;
        let mut with_one = 0;
        for (index, shape) in Shape::ALL.iter().enumerate() {
            let (full, far) = (&set.ranges[index], &set.far_ranges[index]);
            if far == full {
                assert!((full.end - full.start) / 3 < most * FAR_SAVING, "{shape:?} has {} triangles and no far model", (full.end - full.start) / 3);
                continue;
            }
            with_one += 1;
            let triangles = (far.end - far.start) / 3;
            assert!(triangles <= most, "{shape:?}'s far model has {triangles} triangles");
            assert!(triangles * FAR_SAVING <= (full.end - full.start) / 3, "{shape:?}'s far model saves too little");
        }
        assert!(with_one * 2 > Shape::COUNT, "only {with_one} shapes have far models");
        for shape in [Shape::Tank, Shape::TankHull, Shape::Factory, Shape::Battleship, Shape::Gunship, Shape::Commander] {
            assert_ne!(set.far_ranges[shape as usize], set.ranges[shape as usize], "{shape:?} should have a far model");
        }
    }

    /// A far model stands where its shape does: inside the shape's own bounds, reaching most of
    /// the way across them, so that a unit keeps its place, size, and proportions as it shrinks.
    #[test]
    fn a_far_model_keeps_its_shapes_place_and_size() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            if set.far_ranges[index] == set.ranges[index] {
                continue;
            }
            let bounds = |vertices: &[MeshVertex]| {
                let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for vertex in vertices.iter().filter(|vertex| vertex.material & motion::FLASH == 0) {
                    low = low.min(Vec3::from(vertex.position));
                    high = high.max(Vec3::from(vertex.position));
                }
                (low, high)
            };
            let (low, high) = bounds(&shape_vertices(&set, index));
            let (far_low, far_high) = bounds(&far_vertices(&set, index));
            for axis in 0..3 {
                assert!(far_low[axis] >= low[axis] - 1e-4 && far_high[axis] <= high[axis] + 1e-4, "{shape:?}'s far model leaves its shape's bounds on axis {axis}");
            }
            // Seen from above it covers at least a third of the shape's width and length.
            for axis in 0..2 {
                assert!(far_high[axis] - far_low[axis] >= (high[axis] - low[axis]) / 3.0 - 1e-4, "{shape:?}'s far model is too small on axis {axis}");
            }
        }
    }

    /// A far model shows its shape's colors: where the shape shows team color from above, so
    /// does its far model, and its sides are the body's color.
    #[test]
    fn a_far_model_shows_its_shapes_colors() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            if set.far_ranges[index] == set.ranges[index] {
                continue;
            }
            let far = far_vertices(&set, index);
            let kinds = |vertices: &[MeshVertex]| {
                let mut seen = [false; Material::Fire as usize + 1];
                for vertex in vertices.iter().filter(|vertex| vertex.normal[2] > 0.5 && vertex.material & motion::FLASH == 0) {
                    seen[(vertex.material & motion::MATERIAL_MASK) as usize] = true;
                }
                seen
            };
            let (own, shown) = (kinds(&shape_vertices(&set, index)), kinds(&far));
            for material in 0..=Material::Fire as usize {
                // (Team color is always there, in the speck that grows into the dot.)
                assert!(!shown[material] || own[material] || material == Material::Trim as usize, "{shape:?}'s far model shows a material its shape does not show from above: {material}");
            }
            assert!(far.iter().filter(|vertex| vertex.normal[2].abs() < 0.5).all(|vertex| vertex.material & motion::MATERIAL_MASK == Material::Hull as u32), "{shape:?}'s far model's sides are the body's color");
            assert!(far.iter().all(|vertex| vertex.material & (motion::SPIN | motion::SWING | motion::RECOIL | motion::FLASH) == 0), "{shape:?}'s far model has nothing that moves");
        }
    }

    /// A far model turns into the same dot its shape does: it has a corner in every quarter, and
    /// one face whose corners are in all four, which grows into the whole square.
    #[test]
    fn every_far_model_fills_a_dot() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            if set.far_ranges[index] == set.ranges[index] {
                continue;
            }
            let range = set.far_ranges[index].clone();
            let indices = &set.indices[range.start as usize..range.end as usize];
            // The last face added is the speck: two triangles over the four corners.
            let speck: Vec<[f32; 3]> = indices[indices.len() - 6..].iter().map(|&vertex| set.vertices[vertex as usize].position).collect();
            for (x_sign, y_sign) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                assert!(speck.iter().any(|corner| corner[0] * x_sign > 0.0 && corner[1] * y_sign > 0.0), "{shape:?}'s far model has no corner in quarter ({x_sign}, {y_sign})");
            }
            assert!(speck.iter().all(|corner| corner[0].abs() <= FAR_DOT_SPECK && corner[1].abs() <= FAR_DOT_SPECK), "{shape:?}'s speck is too small to see");
        }
    }

    /// How a far model is worked out, on a shape simple enough to check by hand: one box for
    /// each cell the shape covers, as high as the shape is there, topped with its color there.
    #[test]
    fn a_far_model_is_one_box_for_each_cell_its_shape_covers() {
        let mut mesh = MeshBuilder::default();
        // An L: a long bar along the left, and a foot at the front right.
        mesh.paint(Material::Hull);
        mesh.block([-0.5, -0.5, -0.5], [-0.2, 0.5, 0.0]);
        mesh.paint(Material::Trim);
        mesh.block([-0.2, 0.2, -0.5], [0.5, 0.5, -0.2]);
        let model = far_model(&mesh.vertices, &mesh.indices, 3);
        // The bar fills the left column of three cells, and the foot the other two at the front.
        assert_eq!(model.boxes.len(), 5, "{:?}", model.boxes.iter().map(|part| (part.min, part.max)).collect::<Vec<_>>());
        let at = |x: f32, y: f32| model.boxes.iter().find(|part| part.min[0] < x && x < part.max[0] && part.min[1] < y && y < part.max[1]);
        let bar = at(-0.4, 0.0).expect("the bar");
        assert!((bar.max[2] - 0.0).abs() < 1e-3 && bar.top == Material::Hull as u32, "as high as the bar, and its color");
        let foot = at(0.3, 0.4).expect("the foot");
        assert!((foot.max[2] + 0.2).abs() < 1e-3 && foot.top == Material::Trim as u32, "as high as the foot, and its color");
        assert!(at(0.3, -0.3).is_none(), "nothing where the shape is not");
        assert_eq!(model.triangles(), 52);
    }

    /// When zoomed out, each vertex moves to a corner of a dot based on its quadrant, so a shape
    /// needs vertices in every quadrant to fill the dot.
    #[test]
    fn every_shape_can_fill_a_dot() {
        let set = MeshSet::build();
        for (index, shape) in Shape::ALL.iter().enumerate() {
            // A muzzle flash is drawn only close up, and never as a dot.
            if *shape == Shape::MuzzleFlash {
                continue;
            }
            let vertices = shape_vertices(&set, index);
            for (x_sign, y_sign) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let found = vertices.iter().any(|vertex| vertex.position[0] * x_sign > 0.0 && vertex.position[1] * y_sign > 0.0);
                assert!(found, "{shape:?} has nothing in quadrant ({x_sign}, {y_sign})");
            }
        }
    }
}
