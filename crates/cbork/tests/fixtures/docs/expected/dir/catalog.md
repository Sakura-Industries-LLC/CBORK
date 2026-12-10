# Garden Catalog

Plants offered by a small garden shop.

## Plants

Entries for single plants.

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

## Prices

Prices are whole cents.

The price of one plant.

```cddl
price = uint
```

### `season`

The season a plant is sold in.

```cddl
season = "spring" / "summer"
```

### `season` additions

Later seasons added by the shop.

```cddl
season /= "autumn"
```
