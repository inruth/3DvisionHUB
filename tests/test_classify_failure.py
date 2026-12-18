"""lib/gsp_machine.py: which failures the runner retries as out of memory."""

from gsp_machine import classify_failure


def test_cuda_out_of_memory():
    assert classify_failure('torch.OutOfMemoryError: CUDA out of memory. Tried to allocate 2.00 GiB', 1, 0) == 'vram'
    assert classify_failure('RuntimeError: CUBLAS_STATUS_ALLOC_FAILED when calling cublasCreate', 1, 0) == 'vram'


def test_ram():
    assert classify_failure('numpy.core._exceptions.MemoryError: Unable to allocate', 1, 0) == 'ram'
    assert classify_failure('terminate called after throwing an instance of std::bad_alloc', 134, 0) == 'ram'


def test_other_failures_are_not_retried():
    assert classify_failure('ValueError: bad input', 1, 0) is None
    assert classify_failure('', 2, 0) is None
