"""glassine-settings: the device's touch and e-ink settings app.

Settings draws itself at the factor of the display it is on (spec 012), its text at
absolute sizes: GDK_DPI_SCALE, the text scale the session gives whole-scale-only GTK apps
(FR-031), is not for it and is taken out of its environment before GTK starts.
GDK_DPI_SCALE below keeps it for the programs Settings starts (predict.open_folder)."""
import os

GDK_DPI_SCALE = os.environ.pop("GDK_DPI_SCALE", None)

# The session's GTK module (glassine-ink, spec 003) announces the ink areas of the canvas widgets it
# knows by type name: Settings' only one is the Pen page's try-out area (spec 023). The list replaces the
# module's default, so it is Settings' own and not for the programs it starts.
INK_WIDGETS = "GlassinePenTray"
INK_WIDGETS_WAS = os.environ.get("GLASSINE_INK_WIDGETS")
os.environ["GLASSINE_INK_WIDGETS"] = INK_WIDGETS


def child_env():
    """the environment for a program Settings starts: its own text scale back, the ink areas' list as it was"""
    env = dict(os.environ)
    if GDK_DPI_SCALE is not None:
        env["GDK_DPI_SCALE"] = GDK_DPI_SCALE
    if INK_WIDGETS_WAS is None:
        env.pop("GLASSINE_INK_WIDGETS", None)
    else:
        env["GLASSINE_INK_WIDGETS"] = INK_WIDGETS_WAS
    return env
