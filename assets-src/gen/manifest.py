"""Every generated image of Realmforge: id -> (prompt, width, height, cutout).
cutout=True: generated on a flat background and cut out to a transparent sprite."""

STYLE = ("hand-painted digital fantasy strategy game art, rich saturated colours, soft painterly "
         "shading, crisp clean silhouette, warm key light from the upper left, high detail, "
         "polished commercial 2D game asset")
SPRITE = "full body, centered, whole figure visible, isolated on a plain flat light grey background, no ground, no shadow, no text, no border"
OBJ = "three-quarter top-down view, centered, whole object visible, isolated on a plain flat light grey background, no text, no border"

FACTION_LOOK = {
    "emberkin": "volcanic forge folk, ember-red, charcoal and brass, glowing molten cracks",
    "tidewardens": "coastal sea folk, teal, sea-blue and pearl white, coral and shell details",
    "thornfolk": "forest wild folk, moss green, bark brown and autumn gold, thorns and leaves",
}

UNITS = {
    "emberkin.cinderling": "a small impish ember sprite creature with a body of glowing coals and stubby horns, holding a tiny spear",
    "emberkin.forge_thrower": "a sturdy soot-covered forge worker hurling a red-hot iron ball from a sling, leather apron, brass goggles",
    "emberkin.slag_hauler": "a hulking broad-shouldered slag hauler swinging a huge cleaver made from cooled slag, molten veins on his arms",
    "emberkin.ember_kite": "a flying fire bird-lizard with burning kite-shaped wings and a long smouldering tail",
    "emberkin.anvilguard": "a heavily armoured guardian in brass plate carrying an anvil-shaped tower shield and a warhammer",
    "emberkin.kiln_colossus": "a giant walking kiln golem of fired brick and iron bands, a roaring furnace glowing in its chest",
    "emberkin.magma_sovereign": "a majestic magma dragon with wings of cooling lava crust and a crown of obsidian horns",
    "tidewardens.shoreling": "a small amphibious shore dweller with fins and a driftwood spear, wearing a shell helmet",
    "tidewardens.reed_archer": "a slender archer with a longbow of river reed, cloak of woven sea grass, quiver of shell-tipped arrows",
    "tidewardens.brine_warden": "a stout sea warden in barnacled armour holding a trident and a round shell shield, dripping with water",
    "tidewardens.gull_skirmisher": "a winged gull-folk skirmisher with grey-white feathered wings, throwing javelins",
    "tidewardens.coral_bulwark": "a massive armoured defender grown from pink and white coral, holding a great coral wall shield",
    "tidewardens.surge_lancer": "a knight riding a sea horse mount, wielding a long lance trailing a wave of water",
    "tidewardens.leviathan_regent": "a colossal crowned sea serpent rising in coils, teal scales, pearl crown, glowing eyes",
    "thornfolk.sprout": "a small walking sapling creature with leaf hair and a twig club, cute but fierce",
    "thornfolk.hollow_slinger": "a lanky hooded forest hunter made of hollow bark, swinging a sling loaded with a seed pod",
    "thornfolk.bramble_ram": "a charging ram beast with curled horns wrapped in thorny brambles and mossy fleece",
    "thornfolk.canopy_hawk": "a great green-gold hawk in mid-flight with leaf-patterned feathers, wings fully spread, talons extended, flying in the air, no perch, no branch, no rock",
    "thornfolk.elder_treant": "an old walking tree with a wise bark face, mossy beard and branch arms",
    "thornfolk.wyrdbough_warden": "a tall druid-like warden of twisted living wood holding a glowing staff of green magic",
    "thornfolk.worldroot_guardian": "a gigantic ancient root titan, a mountain of roots and stone with a glowing heart-seed",
}

HEROES = {
    "kestra_vael": ("emberkin", "a stern woman foundry captain in brass-trimmed armour, short dark hair, soot on her cheek"),
    "ignis_morrow": ("emberkin", "a young mystic glassblower with wild red hair, glowing glass vials on a bandolier, ember-lit eyes"),
    "dorran_slagwell": ("emberkin", "a burly bearded former miner in scarred leather and iron pauldrons, kind tired eyes"),
    "maren_tidewell": ("tidewardens", "a composed woman gate-keeper in teal and silver armour, braided grey-blue hair, seashell clasp"),
    "orla_quillmere": ("tidewardens", "a lighthouse scribe mystic with spectacles, ink-stained fingers, a lantern of blue light"),
    "brinn_wickhollow": ("thornfolk", "a weathered forest ranger with an oak-leaf cloak, bow over shoulder, braided brown hair"),
    "sylvine_ashgrove": ("thornfolk", "a mysterious hedge-witch with flowers in her silver hair, green glowing eyes, bark-woven shawl"),
    "peregrin_moss": ("thornfolk", "a cheerful travelling wanderer with a mossy hooded cloak, rolled maps, walking stick"),
}

TOWN_BUILDINGS = {  # per faction
    "keep": "the town's grand central keep and castle",
    "hall": "a town hall with a treasury",
    "fort": "a fortified gatehouse with walls",
    "market": "a market square with stalls and a well",
    "tavern": "a cosy tavern with a hanging sign and lit windows",
    "mage": "a tall mage tower with glowing windows",
    "forge": "a forge yard workshop with a smoking smithy chimney, a big anvil, a timber crane and half-built wooden siege engines in an open yard",
    "rumor_hall": "a narrow shadowy guildhouse of whisperers with a crooked tower, shuttered windows, a lantern over the door and a messenger pigeon loft on the roof",
    "shipyard": "a boatwright's slipway: an open timber boat shed beside a sloping wooden launching ramp, a half-built clinker rowing boat hull on wooden stocks, stacked planks, tar barrels and coiled rope, no water, no people",
    "dwelling_1": "a small dwelling where the faction's weakest creatures live",
    "dwelling_2": "a workshop lodge for archers or throwers",
    "dwelling_3": "a sturdy yard or pen for brutes",
    "dwelling_4": "a high roost for flying creatures",
    "dwelling_5": "a great armoured hall for elite guards",
    "dwelling_6": "a huge sanctum for giant creatures",
    "dwelling_7": "a majestic spire or grotto for the faction's legendary creature",
}

MAP_OBJECTS = {
    "town.emberkin": "a walled fantasy town of forge folk on a volcanic rock, red banners, chimneys glowing",
    "town.tidewardens": "a walled coastal fantasy town with a lighthouse, white walls and teal roofs",
    "town.thornfolk": "a fantasy forest town built into giant trees, wooden walls, leafy roofs, golden lanterns",
    "mine.gold": "a gold mine entrance in a rocky hill with a mine cart full of gold nuggets",
    "mine.timber": "a sawmill hut with stacked logs and a water wheel",
    "mine.stone": "a stone quarry with cut blocks and a wooden crane",
    "mine.aether": "a mystic well emitting swirling pale blue aether mist",
    "mine.glimmer": "a crystal cave with bright violet glimmer crystals growing out of rock",
    "mine.brimsalt": "an orange brimsalt evaporation pit with steaming salt crystals",
    "pile.gold": "a pile of gold coins and a small open sack",
    "pile.timber": "a small stack of cut timber logs",
    "pile.stone": "a small pile of grey cut stones",
    "pile.aether": "a glass flask of swirling pale blue aether",
    "pile.glimmer": "a cluster of violet glimmer crystals",
    "pile.brimsalt": "a heap of orange brimsalt crystals",
    "chest": "a wooden treasure chest with iron bands, slightly open with golden glow",
    "shrine": "a small mossy stone shrine with a glowing rune",
    "portal": "a ring of ancient standing stones with a swirling magic portal",
    "deepway": "a wide stone archway entrance to underground stairs leading down into darkness, carved weathered grey stone blocks with a rune keystone, two small iron braziers, warm amber light glowing from the depths",
    "stalagmite": "a cluster of tall pointed dark brown cavern stalagmite rocks",
    "glowcap": "a small cluster of tall bioluminescent cavern mushrooms with glowing teal caps",
    "lair": "a creature den dug into a rocky grassy mound, a dark cave mouth framed by wooden stakes, scattered bones and a crude carved totem",
    "trading_post": "a small wandering merchant trading post, a striped canvas tent over a wooden counter, crates, barrels, sacks and a hand cart",
    "observatory": "a small round stone stargazer tower with a domed roof and a large brass telescope pointing at the sky",
    "wellspring": "a round mossy stone basin overflowing with glowing turquoise spring water, small ferns around it",
    "watermill": "a small timber and stone watermill cottage with a large wooden waterwheel on its side, a narrow stone mill race with blue water, flour sacks by the door",
    "windmill": "a small whitewashed round windmill with four large wooden lattice sails with cream canvas, a conical dark red wooden cap, grain sacks at its base",
    "creature_cave": "a large rocky grey crag with a deep dark cave entrance behind a heavy wooden palisade gate half open, glowing eyes in the darkness, claw marks and a tattered pennant pole",
    "hermit": "a hermit scholar's tiny crooked stone hut with a moss roof, stacks of old books and scrolls outside, a candle lantern, a reading lectern and a smoking chimney",
    "charm_font": "an ornate round pale marble fountain with a four-leaf clover shaped finial, golden coins glittering in its clear water, soft golden sparkle",
    "signpost": "a weathered wooden signpost with two blank arrow-shaped boards without any writing, planted among a few stones and wildflowers",
    "relic": "an ancient ornate golden relic resting on a small cracked stone pedestal, soft golden glow around it",
    "tree.oak": "a single lush round deciduous tree",
    "tree.pine": "a single tall dark green pine tree",
    "tree.palm": "a single desert palm tree",
    "tree.snowpine": "a single snow-covered pine tree",
    "tree.dead": "a single dead twisted swamp tree with hanging moss",
    "mountain.1": "a single rocky grey mountain peak with a little snow",
    "mountain.2": "a cluster of two rocky mountain peaks",
    "hill.1": "a small grassy rocky hill",
    "rock.1": "a few mossy boulders",
    "boat": "a small empty wooden sailing boat, clinker-built hull of weathered brown oak with a carved curved prow, a short mast with a plain cream canvas sail, a coil of rope and two oars inside, the whole hull visible, no water, no waves, no people, no flags",
    "hero.emberkin": "a hero on horseback, red and brass armour, red cape",
    "hero.tidewardens": "a hero on horseback, teal and silver armour, blue cape",
    "hero.thornfolk": "a hero on horseback, green and brown leather, leafy cloak",
}

TEXTURES = {  # seamless ground, straight top-down
    "grass": "lush green meadow grass with tiny flowers",
    "forest": "forest floor with moss, ferns and fallen leaves",
    "hills": "dry grassy rocky ground with pebbles",
    "sand": "warm golden desert sand with ripples",
    "snow": "fresh snow with soft blue shadows",
    "swamp": "murky swamp mud with puddles and reeds",
    "water": "deep blue-green sea water with gentle waves",
    "mountain": "grey rocky mountain stone ground",
    "road": "packed dirt road with cobblestones",
    "parchment": "aged parchment paper",
    "wood": "dark polished oak wood planks",
    "cavefloor": "dark underground cavern floor of rough slate-brown rock with small loose stones and fine cracks, dim",
    "fungus": "dark cavern floor overgrown with patches of small bioluminescent mushrooms and glowing teal and violet moss on dark rock",
    "caverock": "solid black-brown jagged cavern bedrock, rough craggy dark stone mass",
}

BACKDROPS = {
    "menu": ("an epic fantasy landscape at golden hour, a castle on a hill, distant volcano, coastline and great forest, banners", 1344, 768),
    "town.emberkin": ("a volcanic valley at dusk, black rock, lava rivers in the distance, smoky orange sky, empty flat plaza ground in the foreground", 1344, 768),
    "town.tidewardens": ("a sunny coastal cove, white cliffs, turquoise sea, lighthouse far away, empty flat sandy plaza ground in the foreground", 1344, 768),
    "town.thornfolk": ("an ancient sunlit forest glade, giant trees, god rays, empty flat mossy clearing in the foreground", 1344, 768),
    "battle.grass": ("a wide empty grassy battlefield seen from above at an angle, meadow, scattered flowers, tree line at the far edge", 1344, 768),
    "battle.volcanic": ("a wide empty volcanic battlefield seen from above at an angle, ash ground, glowing cracks, smoke at the far edge", 1344, 768),
    "battle.shore": ("a wide empty sandy shore battlefield seen from above at an angle, tide pools, waves at the far edge", 1344, 768),
    "battle.forest": ("a wide empty forest clearing battlefield seen from above at an angle, moss and roots, dense trees at the far edge", 1344, 768),
    "battle.snow": ("a wide empty snowy battlefield seen from above at an angle, pine trees at the far edge", 1344, 768),
}

MACHINES = {  # battlefield engines, no faction; drawn facing right
    "thornbow": "a heavy wooden siege crossbow ballista on a wheeled timber trestle, a huge bow of dark wood bound with iron and thorny vines, a long red-fletched bolt loaded, taut pale cord",
    "menders_tent": "a small field hospital tent of cream canvas on wooden poles, the front flap tied open, a green leaf emblem painted on the canvas, rolled bandages, herb baskets and a stool beside it",
    "quiver_wagon": "a small two-wheeled wooden supply cart loaded with bundles of arrows in quivers, sacks of sling stones and a canvas cover, iron-rimmed spoked wheels",
    "catapult": "a wooden siege catapult on four spoked wheels, a tall throwing arm with a rope sling cradle holding a round boulder, iron fittings, coiled ropes",
}

ARTIFACTS = {  # treasures heroes wear: one inventory icon each
    "tin_gorget": "a dented tin throat-guard collar of overlapping plates on a leather strap, scuffed and battle-worn",
    "whetted_spur": "a single steel rider's spur with a sharply filed star rowel and a short leather strap",
    "chalk_charm": "a smooth river chalk pebble amulet with a faintly glowing carved sigil, hung on a knotted cord",
    "inkstained_quill": "a long grey goose feather quill with an ink-stained steel nib and drops of ink",
    "drovers_boots": "a pair of worn brown leather drover's boots, dusty, with brass buckles",
    "copper_tithe_box": "a small round copper strongbox shield with a coin slot and rivets, a few coins spilling out",
    "ember_signet": "a heavy gold signet ring set with a glowing red-hot coal",
    "saltglass_buckler": "a small round buckler of milky fused sea glass in an iron rim",
    "owl_feather_cloak": "a folded soft cloak of brown and cream owl feathers with a bone clasp",
    "wayfinders_lantern": "a brass hand lantern with a flame leaning to one side, glass panes etched with a compass rose",
    "guildmasters_ledger": "a thick leather-bound ledger book with brass corners, a ribbon and a wax seal",
    "thornbound_grimoire": "a spell book bound in dark leather wrapped tightly in living green briar thorns",
    "crown_of_cinders": "a blackened iron crown with jagged points glowing with embers and drifting ash",
    "tidecallers_conch": "a large spiral pearly conch shell with silver bands and a faint blue glow inside",
    "sevenleague_saddle": "a fine riding saddle of tooled red leather with silver stirrups and small wing motifs",
    "heart_of_the_mountain": "a fist-sized lump of raw dark ore with glowing amber veins shaped like a heart",
    "watchfire_helm": "an iron open-faced helmet with a small brass fire-basket crest holding a warm ember",
    "signal_hatchet": "a short hand hatchet with a polished steel head, an ash wood haft wrapped in red cord and a small brass horn tied to it",
    "nightwatch_mantle": "a folded heavy dark navy wool cape with a high collar and a brass lantern-shaped clasp",
    "heronbone_ring": "a single ring carved from pale ivory bone, a tiny heron engraved on it",
    "eelsilver_band": "a single twisted silver finger ring shaped like a coiled eel with one small blue-green stone",
    "millpond_pendant": "a round pendant of smooth dark green water glass in a silver frame shaped like reeds, on a thin chain",
    "waxed_gaiters": "a pair of brown waxed leather gaiters with brass buckles over sturdy walking boots",
    "dustroad_cape": "a short sand-coloured travelling cape with a hood, patched and rolled leather strap",
    "quilted_roadcoat": "a quilted ochre padded travelling coat with horn toggles and a wide leather belt",
    "bellfounders_mallet": "a heavy war mallet whose head is a thick bronze bell-metal block with engraved bands, dark oak handle",
    "drowned_reeves_sabre": "a curved sabre with a sea-green tarnished blade, barnacled bronze guard and a rotting leather grip",
    "beekeepers_veil": "a wide straw beekeeper hat with a fine gauze veil and a few small golden bees",
    "moonwell_diadem": "a delicate silver circlet diadem with a large pale glowing moonstone and thin crescent filigree",
    "riveted_brigandine": "a red leather brigandine vest covered in rows of round brass rivets with buckled straps",
    "oakheart_pavise": "a tall rectangular wooden shield of living oak heartwood with iron rim, a green leaf boss and small sprouting leaves",
    "gamblers_knot": "a single finger ring of braided red and gold cord tied in a lucky knot with a tiny bone die bead",
}

DOLL = {  # the hero screen's paper doll: (prompt, width, height)
    "mannequin": ("a bare wooden armour stand mannequin, a smooth featureless oak figure with jointed arms held slightly away from the body and legs on a round wooden plinth, no face, no armour, no clothes, full figure from head to feet seen straight from the front, perfectly centred, standing in a dim quiet armoury alcove with a plain dark warm stone wall and a soft light from above", 768, 1024),
}

ORDER = ["object/", "building/", "backdrop/", "texture/", "unit/", "portrait/", "artifact/", "doll/"]

def all_jobs():
    jobs = _jobs()
    return dict(sorted(jobs.items(), key=lambda kv: next(i for i, p in enumerate(ORDER) if kv[0].startswith(p))))

def _jobs():
    jobs = {}
    for uid, desc in UNITS.items():
        fac = uid.split(".")[0]
        jobs["unit/" + uid] = (f"{STYLE}. Game unit sprite, three-quarter view facing right: {desc}. {FACTION_LOOK[fac]}. {SPRITE}", 768, 768, True)
    for mid, desc in MACHINES.items():
        jobs["unit/machine." + mid] = (f"{STYLE}. Game war machine sprite, three-quarter side view facing right: {desc}. Weathered oak, brass and iron, no people, no animals. {SPRITE}", 768, 768, True)
    for hid, (fac, desc) in HEROES.items():
        jobs["portrait/" + hid] = (f"{STYLE}. Character portrait, head and shoulders, facing the viewer: {desc}. {FACTION_LOOK[fac]}. Soft dark painted background with a gentle vignette, no text, no border", 640, 640, False)
    for fac, look in FACTION_LOOK.items():
        for bid, desc in TOWN_BUILDINGS.items():
            jobs[f"building/{fac}.{bid}"] = (f"{STYLE}. Town building, {desc}, architecture of {look}. {OBJ}", 768, 768, True)
    for oid, desc in MAP_OBJECTS.items():
        jobs["object/" + oid] = (f"{STYLE}. Adventure map object: {desc}. {OBJ}", 768, 768, True)
    for tid, desc in TEXTURES.items():
        jobs["texture/" + tid] = (f"{STYLE}. Seamless tileable texture, straight top-down orthographic view, evenly lit, no objects, no horizon: {desc}", 768, 768, False)
    for bid, (desc, w, h) in BACKDROPS.items():
        jobs["backdrop/" + bid] = (f"{STYLE}. Wide painted background scene: {desc}. No characters, no text", w, h, False)
    for aid, desc in ARTIFACTS.items():
        jobs["artifact/" + aid] = (f"{STYLE}. Inventory item icon: {desc}. A single object only, filling the frame. {OBJ}", 768, 768, True)
    for did, (desc, w, h) in DOLL.items():
        jobs["doll/" + did] = (f"{STYLE}. {desc}. No people, no text, no border", w, h, False)
    return jobs

if __name__ == "__main__":
    j = all_jobs(); print(len(j), "images")
