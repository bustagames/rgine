"""Free the space of linked test runners in the shared Cargo directory."""
import os
from pathlib import Path
import shutil


def free_runners():
    """Delete linked runners of hundreds of megabytes each. `rgine modules build`
    copied them into their projects, and a hosted runner promises only 14 GB."""
    shared = os.environ.get("RGINE_MODULE_TARGET_DIR")
    if not shared or not Path(shared).is_dir():
        return
    with open(Path(shared) / "rgine-runner.lock", "a") as turn:
        if os.name != "nt":
            # The build holds the same lock, so another run keeps its files.
            import fcntl
            fcntl.flock(turn, fcntl.LOCK_EX)
        for profile in ("debug", "release"):
            shutil.rmtree(Path(shared) / profile / "build/rgine-game-runner", ignore_errors=True)
