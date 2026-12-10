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
