# Library Shelf Records

Records that describe the books on a library shelf.

The records are small and use short field names.

```cddl
;@ CBORK: Library
```

## Shelf Entries

Types that describe one entry on a shelf.

```cddl
;@ CBORK: Export
```

### `shelf-entry`

One book on the shelf.
Each entry has:

* a title,
* an optional author, and
* a list of tags.

```cddl
shelf-entry = {
    title: tstr,
    ? author: tstr,
```

The tags are free text chosen by the librarian.

```cddl
    tags: [* tstr],
    * $$shelf-extra,
}
```

### `labelled`

A generic pair of a label and a value.

```cddl
labelled<value> = [label: tstr, value: value]
```

## Shelf Extras

Optional fields that other modules may add to an entry.

```cddl
;@ CBORK: Export
```

### `loan-fields`

Group of fields for a book that is out on loan.

#### Loan dates

Dates are whole days counted from the start of the year.

```cddl
loan-fields = (
    loaned-on: uint,     ; day the loan started
    due-on: uint,
)

; Register the loan fields as an extra on every entry.
```

### `$$shelf-extra`

Socket extension that adds the loan fields to an entry.

```cddl
$$shelf-extra //= loan-fields

;@ CBORK: Export
```

### `named-shelf`

A shelf with a label.

```cddl
named-shelf = labelled<[* shelf-entry]>
```
