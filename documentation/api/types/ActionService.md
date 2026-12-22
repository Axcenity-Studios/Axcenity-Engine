---
description: "Functions bound to inputs, from game:GetService(\"ActionService\")."
---

# ActionService

Functions bound to inputs, from `game:GetService("ActionService")`. When a bound input goes down, changes or comes up, only the highest-priority action bound to it is called (the latest bound, of equal ones), so a menu can take a key from the game until it's unbound. Input the UI took doesn't reach actions. ClientScripts only.

### Functions

#### BindAction

```luau
ActionService:BindAction(name: string, handler: (string, EnumUserInputState, InputObject) -> (), createTouchButton: boolean, ...: EnumItem): ()
```

Calls `handler(actionName, inputState, inputObject)` for `inputs` (`Enum.KeyCode` or `Enum.UserInputType` items), at the default priority (2000). Binding a name again replaces it. With `createTouchButton` true, players on a touch screen also get a button for it among the touch controls (labelled with its name, or `SetTitle`'s text), which calls the handler with a Touch InputObject, Begin and End; players can move and size it like the rest.

```lua
local ActionService = game:GetService("ActionService")
local function reload(actionName, inputState)
	if inputState == Enum.UserInputState.Begin then
		print("Reloading")
	end
end
ActionService:BindAction("Reload", reload, true, Enum.KeyCode.R)
```

#### BindActionAtPriority

```luau
ActionService:BindActionAtPriority(name: string, handler: (string, EnumUserInputState, InputObject) -> (), createTouchButton: boolean, priority: number, ...: EnumItem): ()
```

BindAction at `priority`: a higher number hides the same inputs from lower ones.

#### SetTitle

```luau
ActionService:SetTitle(name: string, title: string?): ()
```

The text on action `name`'s touch button (its name until set; nil goes back to it).

#### UnbindAction

```luau
ActionService:UnbindAction(name: string): ()
```

Unbinds action `name`, so the inputs go to the next action down.

#### UnbindAllActions

```luau
ActionService:UnbindAllActions(): ()
```

Unbinds every action.

#### GetBoundActionInfo

```luau
ActionService:GetBoundActionInfo(name: string): {[string]: any}
```

Action `name`'s `priorityLevel`, `inputTypes`, `createTouchButton` and `stackOrder`, or an empty table when it isn't bound.

