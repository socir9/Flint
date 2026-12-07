# Flint UI text fonts

These static faces derive from the bundled InterVariable.ttf (Inter 4.1),
copyright The Inter Project Authors. See Inter-LICENSE.txt for SIL OFL 1.1.

FontTools `instantiateVariableFont` pins `opsz=14` and `wght=400`, `500`, or
`600`. The family is renamed to `Flint UI`, with Regular, Medium, and SemiBold
styles, so system Inter installations cannot shadow these embedded faces.
The variable font is retained as the source but is not imported into the app.

Static faces avoid the native Qt renderer's variable-font synthesis path and
give ordinary labels, selectable messages, and headings consistent weights.
