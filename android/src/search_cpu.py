"""CPU tensor operations used by the mobile Lookahead inference path.

The simulator writes directly into NumPy arrays. Keep integer views bitwise
compatible with the upstream action/value buffers. Only FP32 inference and
ordinary (unpinned) CPU buffers are supported.
"""
import contextlib
import numpy as np


int16 = np.int16
int32 = np.int32
uint8 = np.uint8
long = np.int64
float32 = np.float32
bool = np.bool_
log = np.log
nan_to_num = np.nan_to_num
zeros_like = np.zeros_like
ones_like = np.ones_like
full_like = np.full_like
isfinite = np.isfinite
NEG = -1e9
ALIGN = 64


class Tensor(np.ndarray):
    def numpy(self):
        return np.asarray(self)

    def cpu(self):
        return self

    def detach(self):
        return self

    def float(self):
        return self.astype(np.float32, copy=False)

    def double(self):
        return self.astype(np.float64, copy=False)

    def contiguous(self):
        return from_numpy(np.ascontiguousarray(self))

    @property
    def device(self):
        return "cpu"

    def to(self, target, non_blocking=False):
        if target == "cpu":
            return self
        return self.astype(target, copy=False)

    def view(self, *shape, **kwargs):
        if shape and isinstance(shape[0], int):
            return self.reshape(*shape)
        return super().view(*shape, **kwargs)

    def unbind(self, axis):
        return tuple(np.moveaxis(self, axis, 0))

    def masked_fill(self, mask, value):
        return where(mask, value, self)

    def index_put(self, indices, values):
        result = self.copy()
        result[indices] = values
        return result

    def index_add_(self, axis, ids, values):
        np.add.at(np.moveaxis(self, axis, 0), ids, np.moveaxis(values, axis, 0))
        return self

    def index_select(self, axis, ids):
        return self.take(ids, axis=axis)

    def abs(self):
        return np.abs(self)

    def sqrt(self):
        return np.sqrt(self)

    def clamp_min(self, value):
        return np.maximum(self, value)

    def isnan(self):
        return np.isnan(self)

    def nanmean(self, axis):
        valid = ~self.isnan()
        count = valid.sum(axis)
        result = np.full_like(self.sum(axis), np.nan)
        return np.divide(where(valid, self, 0).sum(axis), count.astype(self.dtype),
                         out=result, where=count > 0)


def from_numpy(data):
    return np.asarray(data).view(Tensor)


@contextlib.contextmanager
def no_grad():
    yield


def is_tensor(value):
    return isinstance(value, Tensor)


def zeros(shape, dtype=float32, device="cpu", pin_memory=False):
    return from_numpy(np.zeros(shape, dtype=dtype))


def empty(shape, dtype=float32, device="cpu", pin_memory=False):
    return from_numpy(np.empty(shape, dtype=dtype))


def full(shape, value, dtype=float32, device="cpu"):
    return from_numpy(np.full(shape, value, dtype=dtype))


def sigmoid(x):
    return from_numpy(np.exp(-np.logaddexp(0, -x)))


def where(mask, yes, no):
    return from_numpy(np.where(mask, yes, no))


def stack(items, axis=0):
    return from_numpy(np.stack(items, axis))


def cat(items, axis=0):
    return from_numpy(np.concatenate(items, axis))


def bincount(values, weights=None, minlength=0):
    return from_numpy(np.bincount(values, weights, minlength))


def softmax(x, axis):
    with np.errstate(invalid="ignore"):
        exp = np.exp(x - x.max(axis=axis, keepdims=True))
        return exp / exp.sum(axis=axis, keepdims=True)


def masked_logits(logits, mask):
    return logits.float().masked_fill(mask == 0, NEG)


class HostBatch(dict):
    def __init__(self, buffer, layout, count, arrays):
        # In CPU mode the block already contains the correctly shaped views.
        super().__init__((name, from_numpy(arrays[name])) for name in layout)
        self.flat = buffer

    def to_device(self, device, names):
        return {name: self[name] for name in names}, self.flat


def row_groups(obs, names):
    # Compare every byte of the model inputs, never merge the simulator states.
    columns = [np.asarray(obs[key]) for key in names]
    groups = {}
    first = []
    inverse = []
    for i in range(len(columns[0])):
        key = tuple(column[i].tobytes() for column in columns)
        if key not in groups:
            groups[key] = len(first)
            first.append(i)
        inverse.append(groups[key])
    return first, inverse, from_numpy(len(first)), from_numpy(True)


def group_index(first, inverse, distinct):
    return np.asarray(first, dtype=long), np.asarray(inverse, dtype=long)
