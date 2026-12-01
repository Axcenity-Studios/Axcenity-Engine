//! ProgressBars that follow work by themselves (UI kit): `bar:Track`,
//! `bar:Bind`, `bar:Watch` and `bar:Unbind`, and the `ProgressTracker`
//! that `Track` and `Watch` return.
//!
//! A tracker counts work done out of a total (or named steps), and every
//! bar following it shows where it's got to: its `Value` between its
//! `MinValue` and `MaxValue`, `Indeterminate` while there's no total yet,
//! and a TextLabel, when given, says the step and how far. Its `Changed`,
//! `Completed` and `Failed` are real signals (each a BindableEvent's
//! `Event`, outside the tree), so `Wait` and `Once` work as anywhere else.
//! It's written in Luau: everything it does is what a script could do
//! with the bar's properties and events.

use axcenity_core::ClassName;
use mlua::{Function, Lua};

use crate::instance::{LuaInstance, world_mut};

const PROGRESS: &str = r#"
local pcall, key_of, new_event = ...

-- What each bar follows now, by its key: a function that stops it.
local following = {}

local function check_bar(bar, method)
	if type(bar) ~= "userdata" then
		error(`call it with a colon: bar:{method}(...)`, 3)
	end
	if bar.ClassName ~= "ProgressBar" then
		error(`{method} is a ProgressBar method, not a {bar.ClassName}'s`, 3)
	end
end

local function unbind(bar)
	check_bar(bar, "Unbind")
	local key = key_of(bar)
	local stop = following[key]
	if stop then
		following[key] = nil
		stop()
	end
end

local Tracker = {}
Tracker.__index = Tracker

local function is_tracker(value)
	return type(value) == "table" and getmetatable(value) == Tracker
end

-- Shows `tracker` on `bar` and, if there is one, `label`.
local function show(tracker, bar, label)
	local known = tracker.Total > 0 or tracker.Finished
	bar.Indeterminate = not known
	if known then
		bar.Value = bar.MinValue + (bar.MaxValue - bar.MinValue) * tracker.Fraction
	end
	if label then
		local text
		if tracker.Error ~= "" then
			text = tracker.Error
		elseif tracker.Finished then
			text = "Done"
		else
			local percent = if known then `{math.floor(tracker.Fraction * 100 + 0.5)}%` else ""
			text = if tracker.Step ~= "" and percent ~= "" then `{tracker.Step}… {percent}`
				elseif tracker.Step ~= "" then `{tracker.Step}…`
				else percent
		end
		label.Text = text
	end
end

local function changed(self)
	if self.Total > 0 then
		self.Fraction = math.clamp(self.Done / self.Total, 0, 1)
	end
	for _, follower in self._followers do
		show(self, follower.bar, follower.label)
	end
	self._changed:Fire(self.Fraction, self.Step)
	if not self.Finished and self.Total > 0 and self.Done >= self.Total then
		self:Complete()
	end
end

local function new_tracker(steps)
	local self = setmetatable({
		Done = 0,
		Total = 0,
		Fraction = 0,
		Step = "",
		Finished = false,
		Error = "",
		_names = nil,
		_followers = {},
		_changed = new_event(),
		_completed = new_event(),
		_failed = new_event(),
	}, Tracker)
	self.Changed = self._changed.Event
	self.Completed = self._completed.Event
	self.Failed = self._failed.Event
	if type(steps) == "number" then
		if steps < 0 or steps ~= steps then
			error("a tracker counts up to a total of 0 or more", 3)
		end
		self.Total = steps
	elseif type(steps) == "table" then
		for i, name in steps do
			if type(name) ~= "string" then
				error(`steps are names: step {i} is a {type(name)}`, 3)
			end
		end
		self._names = table.clone(steps)
		self.Total = #steps
		self.Step = steps[1] or ""
	elseif steps ~= nil then
		error(`Track takes a total, a list of step names or a tracker, not a {type(steps)}`, 3)
	end
	return self
end

function Tracker:Set(done, total)
	if self.Finished then
		return
	end
	if total ~= nil then
		self.Total = math.max(0, total)
	end
	self.Done = math.max(0, done)
	if self._names then
		self.Step = self._names[math.min(math.floor(self.Done) + 1, #self._names)] or self.Step
	end
	changed(self)
end

function Tracker:Advance(amount)
	self:Set(self.Done + (amount or 1))
end

function Tracker:Begin(step)
	if self.Finished then
		return
	end
	if type(step) ~= "string" then
		error("Begin takes the step's name", 2)
	end
	self.Step = step
	local at = self._names and table.find(self._names, step)
	if at then
		self.Done = at - 1
	end
	changed(self)
end

function Tracker:Complete()
	if self.Finished then
		return
	end
	self.Finished = true
	self.Done = math.max(self.Done, self.Total)
	self.Fraction = 1
	for _, follower in self._followers do
		show(self, follower.bar, follower.label)
	end
	self._changed:Fire(1, self.Step)
	self._completed:Fire()
end

function Tracker:Fail(message)
	if self.Finished then
		return
	end
	self.Finished = true
	self.Error = if message == nil or message == "" then "Failed" else tostring(message)
	for _, follower in self._followers do
		show(self, follower.bar, follower.label)
	end
	self._failed:Fire(self.Error)
end

function Tracker:Run(work)
	if type(work) == "function" then
		work = { work }
	elseif type(work) ~= "table" then
		error("Run takes a function, or a list of functions or {name, function} pairs", 2)
	end
	if self.Total == 0 then
		self.Total = #work
	end
	for i, item in work do
		local name, step = nil, item
		if type(item) == "table" then
			name, step = item[1], item[2]
		end
		if type(step) ~= "function" then
			error(`step {i} isn't a function`, 2)
		end
		if name then
			self:Begin(name)
		end
		local ok, message = pcall(step, self)
		if not ok then
			self:Fail(message)
			return false, self.Error
		end
		if self.Finished then
			break
		end
		self:Set(math.max(self.Done, i))
	end
	self:Complete()
	if self.Error ~= "" then
		return false, self.Error
	end
	return true
end

local function follow(bar, tracker, label)
	if
		label ~= nil
		and (type(label) ~= "userdata" or not (label:IsA("TextLabel") or label:IsA("TextButton")))
	then
		error("the label to show the step in must be a TextLabel or TextButton", 3)
	end
	unbind(bar)
	local follower = { bar = bar, label = label }
	table.insert(tracker._followers, follower)
	following[key_of(bar)] = function()
		local at = table.find(tracker._followers, follower)
		if at then
			table.remove(tracker._followers, at)
		end
	end
	show(tracker, bar, label)
end

local function track(bar, steps, label)
	check_bar(bar, "Track")
	local tracker = if is_tracker(steps) then steps else new_tracker(steps)
	follow(bar, tracker, label)
	return tracker
end

local function bind(bar, instance, property, max_property)
	check_bar(bar, "Bind")
	if type(instance) ~= "userdata" or type(property) ~= "string" then
		error("Bind takes an Instance and the name of one of its number properties", 2)
	end
	local function update()
		local value = instance[property]
		if type(value) ~= "number" then
			error(`{instance.Name}.{property} isn't a number`, 0)
		end
		if max_property then
			bar.MaxValue = instance[max_property]
		end
		bar.Indeterminate = false
		bar.Value = value
	end
	update()
	unbind(bar)
	local connections = { instance:GetPropertyChangedSignal(property):Connect(update) }
	if max_property then
		table.insert(connections, instance:GetPropertyChangedSignal(max_property):Connect(update))
	end
	following[key_of(bar)] = function()
		for _, connection in connections do
			connection:Disconnect()
		end
	end
end

local function watch(bar, signal, count, label)
	check_bar(bar, "Watch")
	if type(count) ~= "number" or count < 1 then
		error("Watch takes the event and how many times it fires before the work is done", 2)
	end
	local tracker = new_tracker(count)
	follow(bar, tracker, label)
	local connection = signal:Connect(function()
		tracker:Advance(1)
	end)
	local stop = following[key_of(bar)]
	following[key_of(bar)] = function()
		connection:Disconnect()
		stop()
	end
	tracker.Completed:Once(function()
		connection:Disconnect()
	end)
	return tracker
end

return track, bind, watch, unbind
"#;

/// The ProgressBar's `Track`, `Bind`, `Watch` and `Unbind`, made once per
/// interpreter.
pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let protected = crate::errors::protected_calls(lua)?;
    let key_of = lua.create_function(|_, bar: LuaInstance| Ok(bar.0.to_bits().to_string()))?;
    let new_event = lua.create_function(|lua, ()| {
        let id = world_mut(lua)?
            .create(ClassName::BindableEvent)
            .map_err(mlua::Error::runtime)?;
        Ok(LuaInstance(id))
    })?;
    let (track, bind, watch, unbind): (Function, Function, Function, Function) = lua
        .load(PROGRESS)
        .set_name("=[engine]")
        .call((protected.pcall, key_of, new_event))?;
    Ok(vec![
        (ClassName::ProgressBar, "Track", track),
        (ClassName::ProgressBar, "Bind", bind),
        (ClassName::ProgressBar, "Watch", watch),
        (ClassName::ProgressBar, "Unbind", unbind),
    ])
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
