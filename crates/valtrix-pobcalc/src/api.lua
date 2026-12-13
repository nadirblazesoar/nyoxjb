-- Valtrix: what the app asks the loaded Path of Building for. Loaded once after the
-- engine starts; every function works on the build last given to VX.load.
--
-- Numbers come from Path of Building's own calculation (`calcsTab`), the same as its
-- sidebar, item tooltips, node power and gem sorting.

VX = {}

local TYPES = { "Physical", "Lightning", "Cold", "Fire", "Chaos" }
local HIT_TYPES = { "Physical", "Fire", "Cold", "Lightning", "Chaos" }

local function num(v)
	v = tonumber(v) or 0
	if v ~= v or v == math.huge or v == -math.huge then return 0 end
	return v
end

local function plain(s)
	s = tostring(s or "")
	s = s:gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", "")
	return s
end

local function calcs() return build.calcsTab end

local function rebuild()
	build.buildFlag = true
	calcs():BuildOutput()
end

-- Main-skill damage (with minions) and the defences from one output table.
local function snap(o)
	o = o or {}
	local m = o.Minion
	return {
		dps = num(o.CombinedDPS) + (m and num(m.CombinedDPS) or 0),
		full_dps = num(o.FullDPS),
		life = num(o.Life),
		es = num(o.EnergyShield),
		mana = num(o.Mana),
		spirit = num(o.Spirit),
		armour = num(o.Armour),
		evasion = num(o.Evasion),
		ehp = num(o.TotalEHP),
		fire = num(o.FireResist),
		cold = num(o.ColdResist),
		lightning = num(o.LightningResist),
		chaos = num(o.ChaosResist),
		block = num(o.EffectiveBlockChance),
		move = num(o.EffectiveMovementSpeedMod),
		str = num(o.Str),
		dex = num(o.Dex),
		int = num(o.Int),
	}
end

-- Average hit per damage type. Attacks keep their numbers per hand.
local function hit_parts(o)
	local hands = {}
	if o.MainHand then hands[#hands + 1] = o.MainHand end
	if o.OffHand then hands[#hands + 1] = o.OffHand end
	if #hands == 0 then hands[1] = o end
	local parts = {}
	for i, t in ipairs(TYPES) do
		local v = 0
		for _, h in ipairs(hands) do v = v + num(h[t .. "HitAverage"]) end
		parts[i] = v / #hands
	end
	return parts
end

-- Config changes made in the app (session only, not saved to the build).
local function apply_config(changes)
	if not changes then return end
	local input = build.configTab.input
	local vars = {}
	for _, v in ipairs(require("Modules.ConfigOptions")) do
		if v.var then vars[v.var] = v end
	end
	for var, value in pairs(changes) do
		local v = vars[var]
		-- List values arrive as text; Path of Building's own may be numbers.
		if v and v.type == "list" then
			for _, o in ipairs(v.list) do
				if tostring(o.val) == tostring(value) then value = o.val end
			end
		end
		input[var] = value
	end
	build.configTab:BuildModList()
end

function VX.load(xml, config)
	VX.xml, VX.changes = xml, config
	loadBuildFromXML(xml, "Valtrix")
	if not build or not build.calcsTab then error("the build did not load") end
	VX.mainGroup = build.mainSocketGroup
	VX.weaponSet = build.itemsTab.activeItemSet.weaponSet
	apply_config(config)
	rebuild()
end

-- Loads the build again: undoes changes made to the tree for a "what if".
local function reload()
	loadBuildFromXML(VX.xml, "Valtrix")
	apply_config(VX.changes)
	rebuild()
end

-- What Path of Building shows about a skill besides its damage.
local function skill_info(o)
	local radius = num(o.AreaOfEffectRadiusMetres)
	return {
		speed = num(o.Speed),
		crit_chance = num(o.CritChance),
		crit_multi = num(o.CritMultiplier),
		hit_chance = num(o.HitChance),
		average = num(o.AverageDamage) > 0 and num(o.AverageDamage) or num(o.AverageHit),
		mana_cost = num(o.ManaCost),
		life_cost = num(o.LifeCost),
		cooldown = num(o.Cooldown),
		duration = num(o.Duration),
		radius = radius,
		projectiles = num(o.ProjectileCount),
		ignite = num(o.IgniteChancePerHit),
		bleed = num(o.BleedChancePerHit),
		poison = num(o.PoisonChancePerHit),
		shock = num(o.ShockChancePerHit),
		freeze = num(o.FreezeChancePerHit),
		electrocute = num(o.ElectrocuteChancePerHit),
		stun = num(o.EnemyStunDuration),
	}
end

-- The weapon sets with a weapon in them (set 1 always).
local function weapon_sets()
	local sets = { 1 }
	local itemSet = build.itemsTab.activeItemSet
	for set = 2, 3 do
		for _, slot in ipairs({ "Weapon 1", "Weapon 2" }) do
			local s = itemSet[weaponSetSlotName(slot, set)]
			if s and (s.selItemId or 0) ~= 0 then
				sets[#sets + 1] = set
				break
			end
		end
	end
	return sets
end

-- Every skill group as if it were the main skill, once per weapon set it is used in.
function VX.groups()
	local groups = build.skillsTab.socketGroupList
	local itemSet = build.itemsTab.activeItemSet
	local out = {}
	for _, set in ipairs(weapon_sets()) do
		itemSet.weaponSet = set
		for i, g in ipairs(groups) do
			if build.skillsTab:GetSocketGroupWeaponSet(g) == set then
				local r = { index = i, set = set, label = plain(g.displayLabel or g.label or "") }
				build.mainSocketGroup = i
				local ok, err = pcall(rebuild)
				if ok then
					local o = calcs().mainOutput or {}
					local active = calcs().mainEnv and calcs().mainEnv.player.mainSkill
					r.skill = active and active.activeEffect and active.activeEffect.grantedEffect
						and active.activeEffect.grantedEffect.name or ""
					r.total = num(o.TotalDPS)
					r.combined = num(o.CombinedDPS)
					r.dot = num(o.TotalDot)
					r.ignite = num(o.IgniteDPS)
					r.bleed = num(o.BleedDPS)
					r.poison = num(o.PoisonDPS)
					r.hit = hit_parts(o)
					local minion = calcs().mainEnv and calcs().mainEnv.minion
					r.minion = minion and minion.output and num(minion.output.TotalDPS) or 0
					r.info = skill_info(o)
				else
					r.error = plain(err)
				end
				out[#out + 1] = r
			end
		end
	end
	itemSet.weaponSet = VX.weaponSet
	build.mainSocketGroup = VX.mainGroup
	rebuild()
	return out
end

-- Defences of the build as saved (main skill, active weapon set).
function VX.defence()
	local o = calcs().mainOutput or {}
	local max_hit = {}
	for i, t in ipairs(HIT_TYPES) do max_hit[i] = num(o[t .. "MaximumHitTaken"]) end
	return {
		stats = snap(o),
		max_hit = max_hit,
		phys_reduction = num(o.PhysicalDamageReduction),
		evade = num(o.EvadeChance) > 0 and num(o.EvadeChance) or num(o.MeleeEvadeChance),
		deflect = num(o.DeflectChance),
		spell_block = num(o.EffectiveSpellBlockChance),
		resist_over = {
			num(o.FireResistOverCap), num(o.ColdResistOverCap),
			num(o.LightningResistOverCap), num(o.ChaosResistOverCap),
		},
		life_regen = num(o.LifeRegenRecovery),
		es_regen = num(o.EnergyShieldRegenRecovery),
		net_regen = num(o.TotalNetRegen),
		life_unreserved = num(o.LifeUnreserved),
		mana_unreserved = num(o.ManaUnreserved),
		spirit_unreserved = num(o.SpiritUnreserved),
	}
end

-- An item (game text) in each slot it fits, against what is there now.
function VX.item(text)
	local item = new("Item"):Item(text)
	if not item.base then error("Path of Building does not know this item") end
	item:NormaliseQuality()
	item:BuildModList()
	local items = build.itemsTab
	local calcFunc, base = calcs():GetMiscCalculator()
	local weaponSet = calcs().mainEnv and calcs().mainEnv.weaponSet or items.activeItemSet.weaponSet
	local out = { base = snap(base), slots = {} }
	for slotName, slot in pairs(items.slots) do
		local shown = slot.weaponSet or (type(slot.shown) ~= "function" or slot.shown())
		if items:IsItemValidForSlot(item, slotName) and not slot.inactive
			and (not slot.weaponSet or slot.weaponSet == weaponSet) and shown then
			local current = items.items[slot.selItemId]
			local ok, o = pcall(calcFunc, { repSlotName = slotName, repItem = item }, false)
			if ok then
				out.slots[#out.slots + 1] = {
					slot = slotName,
					replaced = current and plain(current.name) or nil,
					stats = snap(o),
				}
			end
		end
	end
	table.sort(out.slots, function(a, b) return a.slot < b.slot end)
	return out
end

-- Allocating each passive one at a time (single-node power, for a heat map) and whole
-- paths of up to `path_depth` points (for "best next points").
function VX.nodes(max_depth, path_depth)
	local spec = build.spec
	local calcFunc, base = calcs():GetMiscCalculator()
	local granted = calcs().mainEnv and calcs().mainEnv.grantedPassives or {}
	local cache = {}
	local nodes, paths = {}, {}
	for id, node in pairs(spec.nodes) do
		local dist = node.pathDist or 1000
		if not node.alloc and node.modKey and node.modKey ~= "" and not granted[id]
			and not node.ascendancyName and not node.isAttribute and dist <= max_depth then
			local key = node.modKey .. "|" .. tostring(node.type)
			local o = cache[key]
			if not o then
				local ok, r = pcall(calcFunc, { addNodes = { [node] = true } }, false)
				o = ok and snap(r) or false
				cache[key] = o
			end
			if o then
				nodes[#nodes + 1] = { id = id, name = plain(node.dn), kind = tostring(node.type), dist = dist, stats = o }
				if node.path and dist <= path_depth and dist > 1 then
					local add = {}
					for _, p in pairs(node.path) do add[p] = true end
					local ok, r = pcall(calcFunc, { addNodes = add }, false)
					if ok then
						local ids = {}
						for _, p in pairs(node.path) do ids[#ids + 1] = p.id end
						paths[#paths + 1] = { id = id, name = plain(node.dn), kind = tostring(node.type), dist = dist, nodes = ids, stats = snap(r) }
					end
				elseif dist == 1 then
					paths[#paths + 1] = { id = id, name = plain(node.dn), kind = tostring(node.type), dist = 1, nodes = { id }, stats = o }
				end
			end
		end
	end
	return { base = snap(base), nodes = nodes, paths = paths }
end

local function families(grantedEffect)
	local f = {}
	for _, name in ipairs(grantedEffect.gemFamily or {}) do f[name] = true end
	return f
end

-- Support gems for skill group `index`: what each socketed support adds (by turning it
-- off) and what each compatible support would add.
function VX.supports(index)
	local group = build.skillsTab.socketGroupList[index]
	if not group then error("no such skill group") end
	build.mainSocketGroup = index
	rebuild()
	local calcFunc, base = calcs():GetMiscCalculator()
	local fast = { nodeAlloc = true, requirementsItems = true, requirementsGems = true, skipEHP = true }
	local actives = group.displaySkillList or {}
	local have, haveFamily = {}, {}
	local current = {}
	local supportCount = 0
	for _, gem in ipairs(group.gemList) do
		local ge = gem.gemData and gem.gemData.grantedEffect
		if ge and ge.support then
			supportCount = supportCount + 1
			have[gem.gemData.name] = true
			for f in pairs(families(ge)) do haveFamily[f] = true end
			if gem.enabled ~= false then
				gem.enabled = false
				local ok, o = pcall(calcFunc, nil, false, fast)
				gem.enabled = true
				if ok then current[#current + 1] = { name = gem.gemData.name, stats = snap(o) } end
			end
		end
	end
	-- The active gem a level higher and with full quality.
	local gemUp
	for _, gem in ipairs(group.gemList) do
		local ge = gem.gemData and gem.gemData.grantedEffect
		if ge and not ge.support and gem.enabled ~= false then
			local level, quality = tonumber(gem.level) or 1, tonumber(gem.quality) or 0
			gemUp = { name = gem.gemData.name, level = level, quality = quality }
			gem.level = level + 1
			local ok, o = pcall(calcFunc, nil, false, fast)
			gem.level = level
			if ok then gemUp.level_up = snap(o) end
			if quality < 20 then
				gem.quality = 20
				ok, o = pcall(calcFunc, nil, false, fast)
				gem.quality = quality
				if ok then gemUp.quality_max = snap(o) end
			end
			break
		end
	end
	local candidates = {}
	for gemId, gemData in pairs(build.data.gems) do
		local ge = gemData.grantedEffect
		if ge and ge.support and not ge.legacy and not ge.fromItem and not have[gemData.name] then
			local clash = false
			for f in pairs(families(ge)) do if haveFamily[f] then clash = true end end
			local fits = false
			for _, active in ipairs(actives) do
				if calcLib.canGrantedEffectSupportActiveSkill(ge, active) then fits = true break end
			end
			if fits and not clash then
				local gem = {
					level = gemData.naturalMaxLevel or 1, quality = 0, count = 1, enabled = true,
					enableGlobal1 = true, enableGlobal2 = true, gemId = gemData.id,
					nameSpec = gemData.name, skillId = gemData.grantedEffectId, gemData = gemData,
				}
				local list = group.gemList
				list[#list + 1] = gem
				local ok, o = pcall(calcFunc, nil, false, fast)
				list[#list] = nil
				if ok then candidates[#candidates + 1] = { name = gemData.name, stats = snap(o) } end
			end
		end
	end
	build.mainSocketGroup = VX.mainGroup
	rebuild()
	return { base = snap(base), supports = supportCount, current = current, candidates = candidates, gem = gemUp }
end

-- The calculation options Path of Building shows for this build (yes/no and lists).
function VX.config()
	local ct = build.configTab
	local out = {}
	local section = ""
	for _, v in ipairs(require("Modules.ConfigOptions")) do
		if v.section then
			section = plain(v.section)
		elseif v.var and (v.type == "check" or v.type == "list") then
			local ctrl = ct.varControls[v.var]
			local shown = false
			if ctrl then
				if type(ctrl.shown) == "function" then
					local ok, s = pcall(ctrl.shown)
					shown = ok and s
				else
					shown = ctrl.shown ~= false
				end
			end
			if shown then
				local value = ct.input[v.var]
				local e = { var = v.var, label = plain(v.label), section = section, kind = v.type }
				if v.type == "check" then
					e.on = value == true
				else
					e.value = tostring(value or (v.list[v.defaultIndex or 1] or {}).val or "")
					e.options = {}
					for _, o in ipairs(v.list) do
						e.options[#e.options + 1] = { val = tostring(o.val), label = plain(o.label) }
					end
				end
				out[#out + 1] = e
			end
		end
	end
	return out
end

-- Changes calculation options (`{ var = value }`), then the caller asks again.
function VX.set_config(changes)
	apply_config(changes)
	rebuild()
end

-- Every number of the character sheet (Path of Building's output for the main skill).
function VX.sheet()
	local o = calcs().mainOutput or {}
	local out = {}
	for k, v in pairs(o) do
		if type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge then
			out[#out + 1] = { k = k, v = v }
		end
	end
	table.sort(out, function(a, b) return a.k < b.k end)
	return out
end

-- Amulet anoints: every notable that can be anointed, allocated on its own on the build
-- without its current anoint.
function VX.anoints()
	local items = build.itemsTab
	local spec = build.spec
	local calcFunc, base = calcs():GetMiscCalculator()
	local slot = items.slots["Amulet"]
	local amulet = slot and items.items[slot.selItemId]
	local current
	local override = {}
	if amulet then
		local copy = new("Item"):Item(amulet:BuildRaw())
		copy.id = amulet.id
		for i = #copy.enchantModLines, 1, -1 do
			local name = copy.enchantModLines[i].line:match("^Allocates (.+)")
			if name then
				current = name
				table.remove(copy.enchantModLines, i)
			end
		end
		if current then
			copy:BuildAndParseRaw()
			override = { repSlotName = "Amulet", repItem = copy }
		end
	end
	local function calc(node)
		local ov = { repSlotName = override.repSlotName, repItem = override.repItem }
		if node then ov.addNodes = { [node] = true } end
		return calcFunc(ov, false)
	end
	local bare = current and snap(calc(nil)) or snap(base)
	local out = { base = bare, with_current = snap(base), current = current, amulet = amulet ~= nil, nodes = {} }
	-- The notables the trade site knows as "Allocates …" are the ones that can be anointed.
	local known = LoadModule("Data/QueryMods").AllocatesXEnchant or {}
	local cache = {}
	for nodeId, entry in pairs(known) do
		local id = tonumber(nodeId)
		local node = id and spec.nodes[id]
		if not node then
			local name = entry.tradeMod and entry.tradeMod.text:match("^Allocates (.+)")
			node = name and spec.tree.notableMap and spec.tree.notableMap[name:lower()]
		end
		if node and not node.alloc and not node.ascendancyName and node.modKey and node.modKey ~= ""
			and plain(node.dn) ~= current then
			local o = cache[node.modKey]
			if o == nil then
				local ok, r = pcall(calc, node)
				o = ok and snap(r) or false
				cache[node.modKey] = o
			end
			if o then
				out.nodes[#out.nodes + 1] = { id = node.id, name = plain(node.dn), stats = o }
			end
		end
	end
	return out
end

-- Tree "what if": allocates (with the path) and refunds (with what depends on it) the
-- given passives in order, calculates, then puts the build back.
function VX.tree_whatif(actions)
	local spec = build.spec
	local _, base = calcs():GetMiscCalculator()
	local before = snap(base)
	local used_before = spec:CountAllocNodes()
	local ok, err = pcall(function()
		for _, a in ipairs(actions) do
			local node = spec.nodes[a.id]
			if node then
				if a.alloc and not node.alloc then
					spec:AllocNode(node)
				elseif not a.alloc and node.alloc and node.type ~= "ClassStart" and node.type ~= "AscendClassStart" then
					spec:DeallocNode(node)
				end
			end
		end
		rebuild()
	end)
	local out
	if ok then
		local ids = {}
		for id in pairs(spec.allocNodes) do ids[#ids + 1] = id end
		table.sort(ids)
		out = {
			base = before, stats = snap(calcs().mainOutput), nodes = ids,
			used_before = used_before, used = spec:CountAllocNodes(),
		}
	end
	reload()
	if not ok then error(err) end
	return out
end

local function source_of(mod)
	local src = tostring(mod.source or "")
	local kind = src:match("^[^:]+") or src
	if kind == "Item" then
		local id = tonumber(src:match("^Item:(%d+)"))
		local item = id and build.itemsTab.items[id]
		return "Item", item and plain(item.name) or (src:match("^Item:%d+:(.+)") or "")
	elseif kind == "Tree" then
		local id = tonumber(src:match("^Tree:(%d+)"))
		local node = id and (build.spec.nodes[id] or build.spec.tree.nodes[id])
		local name = node and plain(node.dn) or ""
		if name == "" then name = plain(src:match("^Tree:(.+)") or "") end
		return "Tree", name
	elseif kind == "Skill" then
		local id = src:match("^Skill:(.+)")
		local sk = id and build.data.skills[id]
		return "Skill", sk and sk.name or id or ""
	end
	return kind, plain(src:match("^[^:]+:(.+)") or "")
end

-- Where a number comes from: the modifiers behind it, per source.
function VX.breakdown()
	local env = calcs().mainEnv
	if not env then return {} end
	local modDB = env.player.modDB
	local o = calcs().mainOutput or {}
	local list = {
		{ key = "Life", names = { "Life" } },
		{ key = "Mana", names = { "Mana" } },
		{ key = "EnergyShield", names = { "EnergyShield", "Defences" } },
		{ key = "Spirit", names = { "Spirit" } },
		{ key = "Armour", names = { "Armour", "ArmourAndEvasion", "Defences" } },
		{ key = "Evasion", names = { "Evasion", "ArmourAndEvasion", "Defences" } },
		{ key = "FireResist", names = { "FireResist", "ElementalResist" } },
		{ key = "ColdResist", names = { "ColdResist", "ElementalResist" } },
		{ key = "LightningResist", names = { "LightningResist", "ElementalResist" } },
		{ key = "ChaosResist", names = { "ChaosResist" } },
		{ key = "Str", names = { "Str" } },
		{ key = "Dex", names = { "Dex" } },
		{ key = "Int", names = { "Int" } },
		{ key = "MovementSpeed", names = { "MovementSpeed" } },
	}
	local skill = env.player.mainSkill
	if skill and skill.skillModList and skill.skillCfg then
		local dmg = { "Damage" }
		local elemental = false
		for _, t in ipairs(TYPES) do
			local hit = num(o[t .. "HitAverage"])
			if o.MainHand then hit = hit + num(o.MainHand[t .. "HitAverage"]) end
			if hit > 0 then
				dmg[#dmg + 1] = t .. "Damage"
				if t ~= "Physical" and t ~= "Chaos" then elemental = true end
			end
		end
		if elemental then dmg[#dmg + 1] = "ElementalDamage" end
		list[#list + 1] = { key = "Damage", names = dmg, db = skill.skillModList, cfg = skill.skillCfg }
		list[#list + 1] = { key = "Speed", names = { "Speed" }, db = skill.skillModList, cfg = skill.skillCfg }
		list[#list + 1] = { key = "CritChance", names = { "CritChance" }, db = skill.skillModList, cfg = skill.skillCfg }
		list[#list + 1] = { key = "CritMultiplier", names = { "CritMultiplier" }, db = skill.skillModList, cfg = skill.skillCfg }
	end
	local out = {}
	for _, e in ipairs(list) do
		local rows, index = {}, {}
		for _, kind in ipairs({ "BASE", "INC", "MORE" }) do
			local ok, tab = pcall(function() return (e.db or modDB):Tabulate(kind, e.cfg, unpack(e.names)) end)
			if ok and tab then
				for _, row in ipairs(tab) do
					local v = tonumber(row.value)
					if v and v == v and v ~= 0 then
						local src, name = source_of(row.mod)
						local k = kind .. "|" .. src .. "|" .. name
						local at = kind ~= "MORE" and index[k]
						if at then
							rows[at].value = rows[at].value + v
						else
							rows[#rows + 1] = { kind = kind, source = src, name = name, value = v }
							index[k] = #rows
						end
					end
				end
			end
		end
		if #rows > 0 then out[#out + 1] = { key = e.key, rows = rows } end
	end
	return out
end

-- Weighted trade search for the item in `slotName`, like Path of Building's "Find best
-- item": every modifier the item category can roll is put on an empty item of the same
-- base, and what it adds per point becomes its weight. `mode`: "damage", "defence" or
-- anything else for both.
function VX.weights(slotName, mode)
	local items = build.itemsTab
	local slot = items.slots[slotName]
	if not slot then error("no such slot") end
	local existing = items.items[slot.selItemId]
	local tradeHelpers = LoadModule("Classes/TradeHelpers")
	local queryStr, category = tradeHelpers.getTradeCategory(slotName, existing)
	if not category or category == "Jewel" then error("this item type has no weighted search") end
	local modData = LoadModule("Data/QueryMods")
	local wd, we = 1, 0.5
	if mode == "damage" then we = 0 elseif mode == "defence" then wd, we = 0, 1 end
	local calcFunc, base = calcs():GetMiscCalculator()
	local b = snap(base)
	local function ratio(o)
		local s = snap(o)
		local r = 0
		if wd > 0 then r = r + wd * math.min(s.dps / (b.dps ~= 0 and b.dps or 1), 2) end
		if we > 0 then r = r + we * math.min(s.ehp / (b.ehp ~= 0 and b.ehp or 1), 2) end
		return r * 1000
	end
	local test = new("Item"):Item("Rarity: RARE\nStat Tester\n" .. (existing and existing.baseName or "Diamond"))
	if not test.base then error("Path of Building does not know this base") end
	local function with(item) return calcFunc({ repSlotName = slotName, repItem = item }, false) end
	local blank = ratio(with(test))
	local weights, seen = {}, {}
	local function swap(line)
		if line:match("increased") then return (line:gsub("([^ ]+) increased", "%1 reduced")) end
		if line:match("reduced") then return (line:gsub("([^ ]+) reduced", "%1 increased")) end
		if line:match("more") then return (line:gsub("([^ ]+) more", "%1 less")) end
		if line:match("less") then return (line:gsub("([^ ]+) less", "%1 more")) end
		return line
	end
	local function run(mods)
		for _, entry in pairs(mods or {}) do
			local range = entry[category]
			if range and not seen[entry.tradeMod.id] then
				seen[entry.tradeMod.id] = true
				local tradeValue = math.ceil((range.max - range.min) * 0.5 + range.min)
				local value = tradeValue
				local sc = entry.specialCaseData or {}
				local line
				if (value == 1 or value == -1) and sc.overrideModLineSingular then
					line = sc.overrideModLineSingular
				elseif (value ~= 1 and value ~= -1) and sc.overrideModLinePlural then
					line = sc.overrideModLinePlural
				elseif sc.overrideModLine then
					line = sc.overrideModLine
				else
					line = entry.tradeMod.text
				end
				if entry.invertOnNegative and value < 0 then
					line = swap(line)
					value = -value
				end
				if line:find("+#") and value >= 0 then
					line = line:gsub("#", value)
				elseif entry.usePositiveSign and value >= 0 then
					line = line:gsub("#", "+" .. tostring(value))
				else
					line = line:gsub("+?#", value)
				end
				line = line:gsub("%(Local%)", "")
				test.explicitModLines[1] = { line = line, custom = true }
				local ok, o = pcall(function()
					test:BuildAndParseRaw()
					return with(test)
				end)
				if ok and tradeValue ~= 0 then
					local diff = ratio(o) - blank
					if diff > 0.01 then
						weights[#weights + 1] = {
							id = entry.tradeMod.id, text = entry.tradeMod.text,
							weight = diff / tradeValue, gain = diff,
						}
					end
				end
			end
		end
	end
	run(modData.Explicit)
	run(modData.Implicit)
	-- The item worn now, as a starting minimum: half of what its own modifiers are worth.
	local current = 0
	if existing then
		test.explicitModLines = {}
		for _, l in ipairs(existing.explicitModLines) do table.insert(test.explicitModLines, l) end
		for _, l in ipairs(existing.implicitModLines) do table.insert(test.explicitModLines, l) end
		local ok, o = pcall(function()
			test:BuildAndParseRaw()
			return with(test)
		end)
		if ok then current = ratio(o) - blank end
	end
	table.sort(weights, function(x, y)
		if x.gain == y.gain then return x.weight > y.weight end
		return x.gain > y.gain
	end)
	return { category = queryStr, min = math.max(current * 0.5, 0), current = current, weights = weights }
end
