"""The combat policy's observation and action encoding (docs/encoding/encoding.pdf).

- `spec_data.py`: the spec's hand-authored data (knots, features, typed card effects). The
  document's tables are generated from it (`docs/encoding/gen_tables.py`), and the model reads it.
- `card_defs.py`: the jar-generated card definitions, for the per-upgrade card target.
- `inventory.py`: the learned tables and the row space a token's summands index.
- `symbolic.py`: a token as the list of its summands (how the tests compare featurizers).
- `featurizer.py` (torch): observation tables -> token bags, compacted and padded.
- `model.py` (torch): the token encoder, the transformer trunk with the relation bias, the heads.

The first four are standard library only and run on the Mac; nothing here imports torch at
package import.
"""
