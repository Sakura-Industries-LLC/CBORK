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
