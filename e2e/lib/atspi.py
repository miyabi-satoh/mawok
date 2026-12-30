#!/usr/bin/env python3
# GNOME の Wayland で、窓の中の要素を、アクセシビリティ (AT-SPI) から読んで押す (linux-gnome.mjs が使う)。
#   atspi.py press <ボタンの名前>     見えている窓のうち、その名前のボタンを1つ押す。押せたら 0、無ければ 1 で終わる
#   atspi.py elements <アプリ>        そのアプリの窓の中の、名前のある要素 (役割・名前・選ばれているか) を JSON で出す
#   atspi.py windows <アプリ>         そのアプリの窓 (名前・フォーカスがあるか・見えているか) を JSON で出す
#   atspi.py press-in <アプリ> <役割> <名前>   そのアプリの窓の中の要素を1つ押す。押せたら 0、無ければ 1 で終わる
import json
import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

# GTK のファイル選択の窓は DIALOG でなく FILE_CHOOSER の役割で出る
WINDOW_ROLES = {Atspi.Role.FRAME, Atspi.Role.WINDOW, Atspi.Role.DIALOG, Atspi.Role.FILE_CHOOSER}


def top_windows():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app is None:
            continue
        try:
            count = app.get_child_count()
        except Exception:
            continue
        for j in range(count):
            try:
                win = app.get_child_at_index(j)
                if win is not None and win.get_role() in WINDOW_ROLES:
                    yield win
            except Exception:
                # 読んでいる間に閉じた窓は飛ばす
                continue


def find_button(node, name, depth=0):
    if depth > 30:
        return None
    try:
        if node.get_role() == Atspi.Role.BUTTON and node.get_name() == name:
            return node
        for k in range(node.get_child_count()):
            found = find_button(node.get_child_at_index(k), name, depth + 1)
            if found is not None:
                return found
    except Exception:
        return None
    return None


def role_name(node):
    # ボタンの役割の名前は、AT-SPI のバージョンで違う (Ubuntu 24.04 は「push button」)
    return node.get_role_name().removeprefix("push ")


def app_elements(app_name):
    """アプリの窓の中の、名前のある要素を、木の順にたどる。読んでいる間に消えた要素は飛ばす"""
    stack = []
    for win in top_windows():
        try:
            if win.get_application().get_name() == app_name:
                stack.append(win)
        except Exception:
            continue
    while stack:
        node = stack.pop()
        try:
            children = [node.get_child_at_index(k) for k in range(node.get_child_count())]
            named = bool(node.get_name())
        except Exception:
            continue
        if named:
            yield node
        stack.extend(child for child in reversed(children) if child is not None)


if sys.argv[1] == "elements":
    found = []
    for node in app_elements(sys.argv[2]):
        try:
            selected = node.get_state_set().contains(Atspi.StateType.SELECTED)
            found.append({"role": role_name(node), "name": node.get_name(), "selected": selected})
        except Exception:
            continue
    print(json.dumps(found, ensure_ascii=False))
elif sys.argv[1] == "windows":
    found = []
    for win in top_windows():
        try:
            if win.get_application().get_name() != sys.argv[2]:
                continue
            states = win.get_state_set()
            found.append(
                {
                    "name": win.get_name(),
                    "active": states.contains(Atspi.StateType.ACTIVE),
                    "showing": states.contains(Atspi.StateType.SHOWING),
                }
            )
        except Exception:
            # 読んでいる間に閉じた窓は飛ばす
            continue
    print(json.dumps(found, ensure_ascii=False))
elif sys.argv[1] == "press-in":
    _, _, app_name, role, name = sys.argv
    for node in app_elements(app_name):
        try:
            if role_name(node) != role or node.get_name() != name:
                continue
            action = node.get_action_iface()
        except Exception:
            continue
        try:
            done = action.do_action(0)
        except Exception:
            # アプリを終えるボタンでは、答えが返る前にアプリが終わることがある。押した結果は、呼ぶ側が見る
            done = True
        sys.exit(0 if done else 1)
    sys.exit(1)
elif sys.argv[1] == "press":
    for win in top_windows():
        if not win.get_state_set().contains(Atspi.StateType.SHOWING):
            continue
        button = find_button(win, sys.argv[2])
        if button is not None:
            button.get_action_iface().do_action(0)
            sys.exit(0)
    sys.exit(1)
