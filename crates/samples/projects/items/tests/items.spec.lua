-- Game tests for items (feature expansion AE-01.2): run them from the
-- editor's Tests panel, or with
-- `cargo run -p axcenity-testing -- crates/samples/projects/items`.
local Items = game:GetService("ItemService")

local hero, backpack, equipment, loot

local function counts(container)
	local out = {}
	for _, item in Items:GetItems(container) do
		table.insert(out, item.Item .. "*" .. item.Count)
	end
	return table.concat(out, ", ")
end

local function find(container, name)
	for _, item in Items:GetItems(container) do
		if item.Item == name then
			return item
		end
	end
	return nil
end

beforeEach(function()
	hero = Test.find("Workspace.Hero")
	backpack = Test.find("Workspace.Hero.Backpack")
	equipment = Test.find("Workspace.Hero.Equipment")
	loot = Test.find("Workspace.Chest.Loot")
	Test.step()
end)

describe("StartingItems", function()
	it("fill the Backpack and the chest when the game starts", function()
		expect(counts(backpack)).toBe("potions:heal*3, gear:helm*1")
		expect(counts(loot)).toBe("gear:sword*1, gear:crown*1, potions:heal*4")
	end)
end)

describe("Stacks", function()
	it("top up to MaxStack, then start a new one", function()
		expect((Items:MoveAll(loot, backpack))).toBe(true)
		expect(counts(backpack)).toBe("potions:heal*5, gear:helm*1, gear:sword*1, gear:crown*1, potions:heal*2")
		expect(Items:Count(backpack, "potions:heal")).toBe(7)
		expect(#Items:GetItems(loot)).toBe(0)
	end)

	it("split, and keep their Id through a whole move", function()
		local potions = find(backpack, "potions:heal")
		local half = Items:Split(backpack, potions.Id, 2)
		expect(Items:GetItem(half).Count).toBe(2)
		expect(Items:GetItem(potions.Id).Count).toBe(1)
		expect((Items:Move(backpack, loot, half))).toBe(true)
		expect(Items:GetItem(half).Container).toBe(loot)
	end)

	it("are refused, changing nothing, when the Backpack is too heavy", function()
		Items:Give(backpack, "gear:sword")
		Items:Give(backpack, "gear:sword")
		Items:Give(backpack, "gear:sword")
		local before = counts(backpack)
		local ok, why = Items:Give(backpack, "gear:sword")
		expect(ok).toBe(false)
		expect(string.find(why, "has room for", 1, true) ~= nil).toBe(true)
		expect(counts(backpack)).toBe(before)
	end)
end)

describe("Drink (an ability that uses an item)", function()
	it("takes a potion and heals by its Heals column", function()
		Test.press("Drink")
		Test.step()
		expect(hero.Health.Health).toBe(75)
		expect(Items:Count(backpack, "potions:heal")).toBe(2)
	end)
end)

describe("Equipment", function()
	it("adds the sword's Strength and puts it in the hero's hand", function()
		Items:MoveAll(loot, backpack)
		local sword = find(backpack, "gear:sword")
		expect((Items:Equip(backpack, equipment, sword.Id))).toBe(true)
		Test.step()
		expect(hero).toHaveAttribute("Strength", 15)
		expect(Items:GetEquipped(equipment, "MainHand").Id).toBe(sword.Id)
		expect(hero.Inventory:FindFirstChild("Sword") ~= nil).toBe(true)

		expect((Items:Unequip(equipment, "MainHand", backpack))).toBe(true)
		Test.step()
		expect(hero).toHaveAttribute("Strength", 10)
		expect(hero.Inventory:FindFirstChild("Sword")).toBe(nil)
	end)

	it("equips the crown only once the hero meets its Requires", function()
		Items:MoveAll(loot, backpack)
		Test.press("Gear")
		Test.step()
		expect(Items:GetEquipped(equipment, "Head").Item).toBe("gear:helm")
		expect(hero).toHaveAttribute("Defense", 2)
		hero:SetAttribute("Level", 5)
		Test.step(0.1)
		Test.press("Gear")
		Test.step()
		expect(Items:GetEquipped(equipment, "Head").Item).toBe("gear:crown")
		expect(find(backpack, "gear:helm") ~= nil).toBe(true)
		expect(hero).toHaveAttribute("Strength", 17)
		expect(hero).toHaveAttribute("Defense", 4)
	end)
end)

describe("World items", function()
	it("are dropped into the world and picked up again", function()
		local potions = find(backpack, "potions:heal")
		local dropped = Items:Drop(backpack, potions.Id, 1, Vector3.new(4, 0.5, 0))
		expect(dropped.Parent).toBe(workspace)
		expect(Items:Count(backpack, "potions:heal")).toBe(2)
		expect(Items:Count(dropped.WorldItem, "potions:heal")).toBe(1)
		expect((Items:Pickup(dropped, backpack))).toBe(true)
		expect(table.find(workspace:GetChildren(), dropped)).toBe(nil)
		expect(Items:Count(backpack, "potions:heal")).toBe(3)
	end)
end)

describe("The chest", function()
	it("gives everything when the hero takes all", function()
		Test.press("Interact")
		Test.step()
		expect(#Items:GetItems(loot)).toBe(0)
		expect(Items:Count(backpack, "gear:crown")).toBe(1)
	end)
end)
