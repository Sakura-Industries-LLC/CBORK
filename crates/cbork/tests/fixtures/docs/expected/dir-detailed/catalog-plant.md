### `plant`

One plant with a name and a height.

An example record in a text block:

```text
# this line is not a heading
name: fern
```

```cddl
plant = {
    name: tstr,
    height: plant-height,
}

; Height in whole centimeters.
plant-height = uint
```
