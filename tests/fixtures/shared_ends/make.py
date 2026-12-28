"""The parts of tests/shared_length_ids.rs (#477), made with build123d. The two `_old_id` files are
two_discs.step saved by Specify before the fix, with "none" and "±0.05" for length:planes:0-6."""

from math import radians

from build123d import Axis, Box, Circle, Cylinder, Pos, Rot, Solid, export_step, extrude
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.gp import gp_Trsf


def disc(r, h, x=0, y=0):
    return Pos(x, y, 0) * extrude(Circle(r), h)


def two(y, x=None):
    return disc(25, 20) + disc(15, 40, x or (-12 if y == -14 else y), y) - Box(60, 8, 10)


export_step(two(-14), "two_discs.step")  # the reporter's part: 52 along x, 54 along y
export_step(two(-13), "two_discs_equal.step")  # 53 both ways
export_step(Rot(0, 0, 30) * two(-14), "two_discs_turned.step")
three = disc(25, 20) + disc(15, 40, -12, -14) + disc(9, 30, 14, 15)
export_step(three, "one_size_each.step")  # curved ends, each pair along one axis only


def baked(part, degrees):
    """`part` with its coordinates turned about z, as another CAD system may write it: the part's
    frame stays put at 90 and 270 degrees, so x and y change places. (Rot above only turns the
    placement, and the frame with it.)"""
    turn = gp_Trsf()
    turn.SetRotation(Axis.Z.wrapped, radians(degrees))
    return Solid(BRepBuilderAPI_Transform(part.solids()[0].wrapped, turn, True, True).Shape())


hole = Pos(14, 8, 0) * Cylinder(3, 80)  # so that the turned part is matched face by face
for degrees in (0, 90, 270):
    export_step(baked(two(-14) - hole, degrees), f"baked_{degrees}.step")
    export_step(baked(two(-13) - hole, degrees), f"baked_equal_{degrees}.step")

# The equal part revised to 53 and 54, then turned: its new y is the old x.
export_step(baked(two(-14, -13) - hole, 270), "baked_revised_270.step")

# Two solids: a curved face of the second is on one bound with face 6, so the 54 along y is
# measured to it and the two sizes are between different faces.
first = two(-14) - Pos(-12, -14, 40) * Box(4, 40, 6) - Pos(8, 0, 20) * Box(4, 60, 6)
second = Pos(0, 0, 60) * disc(5, 10, 10, -24) - Pos(10, -24, 60) * Box(20, 4, 8)
export_step(first + second, "two_solids.step")
