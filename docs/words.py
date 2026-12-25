"""Makes words.bin and words-unit.bin for `examples/measure.rs`.

    python3 docs/words.py en_core_web_lg-3.7.1-py3-none-any.whl     needs numpy

The file is from https://github.com/explosion/spacy-models/releases (MIT, 588 MB).
It holds 514,157 word vectors of 300 numbers (GloVe).
"""
import io
import sys
import zipfile
import numpy as np

with zipfile.ZipFile(sys.argv[1]) as z:
    raw = z.read("en_core_web_lg/en_core_web_lg-3.7.1/vocab/vectors")
V = np.load(io.BytesIO(raw[raw.index(b"\x93NUMPY"):]))
V = V[np.linalg.norm(V, axis=1) > 0]
dice, asked = np.random.default_rng(1), 200
for name, X in (("words.bin", V), ("words-unit.bin", V / np.linalg.norm(V, axis=1, keepdims=True))):
    X = X.astype("<f4")[dice.permutation(len(X))]
    with open(name, "wb") as f:
        np.array([len(X) - asked, X.shape[1], asked], "<u4").tofile(f)
        X[asked:].tofile(f)
        X[:asked].tofile(f)
    print(name, X.shape)
