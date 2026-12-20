// Uses the real window with a mouse and a keyboard, then closes it. Run by editing.rs.
import QtQuick
import QtTest
import net.lemche.pumpface

Main {
    id: window

    function check(what: string, is: var, expected: var): void {
        if (JSON.stringify(is) !== JSON.stringify(expected)) {
            console.error(`FAILED ${what}: ${JSON.stringify(is)}, not ${JSON.stringify(expected)}`);
            Qt.exit(3);
            throw new Error(what);
        }
    }

    function rect(): var {
        return [view.selectedX, view.selectedY, view.selectedWidth, view.selectedHeight];
    }

    // From the panel's pixels to the mouse area's.
    function at(x: real, y: real): point {
        const fit = view.width / view.panelWidth;
        return Qt.point(view.x + x * fit, view.y + y * fit);
    }

    function dragTo(fromX: real, fromY: real, toX: real, toY: real): void {
        const from = at(fromX, fromY);
        const to = at(toX, toY);
        input.mousePress(mouse, from.x, from.y, Qt.LeftButton, Qt.NoModifier, -1);
        input.mouseMove(mouse, (from.x + to.x) / 2, (from.y + to.y) / 2, -1, Qt.LeftButton, Qt.NoModifier);
        input.mouseMove(mouse, to.x, to.y, -1, Qt.LeftButton, Qt.NoModifier);
        input.mouseRelease(mouse, to.x, to.y, Qt.LeftButton, Qt.NoModifier, -1);
    }

    function script(): void {
        check("nothing is selected at first", view.selectedKind, "");
        dragTo(200, 150, 303, 254);
        check("the text is selected and moved", [view.selectedKind, rect()], ["text", [200, 200, 200, 100]]);
        dragTo(400, 300, 450, 350);
        check("the corner resizes", rect(), [200, 200, 250, 150]);
        check("there is something to save", view.changed, true);

        input.keyClick(Qt.Key_Right, Qt.NoModifier, -1);
        check("an arrow key moves one pixel", rect()[0], 201);
        input.keyClick(Qt.Key_Z, Qt.ControlModifier, -1);
        check("Ctrl+Z undoes it", rect()[0], 200);

        labelField.forceActiveFocus();
        labelField.selectAll();
        input.keyClickChar("H", Qt.NoModifier, -1);
        input.keyClickChar("i", Qt.NoModifier, -1);
        check("typing changes the text", view.selectedLabel, "Hi");
        input.keyClick(Qt.Key_Backspace, Qt.NoModifier, -1);
        check("Backspace in the field edits the text only", [view.selectedKind, view.selectedLabel], ["text", "H"]);

        add("ring");
        check("a new widget is selected", [view.selectedKind, view.selectedSensor], ["ring", 0]);
        add("clock");
        input.keyClick(Qt.Key_Delete, Qt.NoModifier, -1);
        check("Delete removes the clock", view.selectedKind, "");

        window.close();
        check("closing asks first", [window.visible, closeDialog.visible], [true, true]);
        closeDialog.close();
        next(() => !closeDialog.visible, saveScript);
    }

    function saveScript(): void {
        input.keyClick(Qt.Key_S, Qt.ControlModifier, -1);
        check("Ctrl+S saves", [view.changed, view.error], [false, ""]);
        backgroundDialog.open();
        next(() => backgroundDialog.opened, backgroundScript);
    }

    // The picture is 400 x 200 pixels, so the largest part that fills the panel is 112.5 x 200.
    function backgroundScript(): void {
        const cut = () => [view.cutX, view.cutY, view.cutWidth, view.cutHeight];
        const area = backgroundDialog.pictureArea;
        const folder = `file://${view.file.replace("layout.yaml", "")}`;

        backgroundDialog.choose(folder + "layout.yaml");
        check("a text file is refused", [backgroundDialog.problem.length > 0, view.changed], [true, false]);
        backgroundDialog.choose(folder + "from/My photo.png");
        check("the picture is tried", [backgroundDialog.problem, view.backgroundFit, view.changed], ["", "fill", true]);
        check("its middle fills the panel", cut(), [143.75, 0, 112.5, 200]);
        check("the dialogue shows it", Math.round(area.width / area.height * 100), 200);

        const middle = Qt.point(area.width / 2, area.height / 2);
        input.mouseWheel(area, middle.x, middle.y, Qt.NoButton, Qt.NoModifier, 0, 120, -1);
        view.redraw();
        check("the wheel zooms in", Math.round(view.backgroundZoom * 100), 110);
        backgroundDialog.zoomTo(2);
        view.redraw();
        input.mousePress(area, middle.x, middle.y, Qt.LeftButton, Qt.NoModifier, -1);
        input.mouseMove(area, middle.x - 20, middle.y, -1, Qt.LeftButton, Qt.NoModifier);
        input.mouseMove(area, middle.x - area.width, middle.y, -1, Qt.LeftButton, Qt.NoModifier);
        input.mouseRelease(area, middle.x - area.width, middle.y, Qt.LeftButton, Qt.NoModifier, -1);
        view.redraw();
        check("the frame moves, and stops at the edge", cut(), [0, 50, 56.25, 100]);

        input.keyClick(Qt.Key_Escape, Qt.NoModifier, -1);
        check("Escape puts everything back", [view.changed, view.backgroundPicture], [false, ""]);
        next(() => !backgroundDialog.visible, () => {
            backgroundDialog.open();
            next(() => backgroundDialog.opened, keepScript);
        });
    }

    function keepScript(): void {
        backgroundDialog.choose(`file://${view.file.replace("layout.yaml", "from/My photo.png")}`);
        backgroundDialog.cut(2, 0, 100);
        view.tryDim(0.5);
        view.redraw();
        backgroundDialog.accept();
        next(() => !backgroundDialog.visible, () => {
            input.keyClick(Qt.Key_Z, Qt.ControlModifier, -1);
            check("the background is one step to undo", view.backgroundPicture, "");
            view.redo(); // Its key depends on the desktop.
            view.redraw();
            check("and to redo", view.backgroundPicture.length > 0, true);
            input.keyClick(Qt.Key_S, Qt.ControlModifier, -1);
            check("the background is saved", [view.changed, view.error], [false, ""]);
            settingsScript();
        });
    }

    function settingsScript(): void {
        view.selectNone();
        check("the theme is shown", [themeBox.visible, themeBox.currentText], [true, "Quantum Dark"]);
        themeBox.forceActiveFocus();
        input.keyClick(Qt.Key_Down, Qt.NoModifier, -1);
        input.keyClick(Qt.Key_Down, Qt.NoModifier, -1);
        check("the arrow keys choose a theme", [view.theme, themeBox.currentText], ["pumpface", "Pumpface"]);
        view.changeBackgroundColour("#102030");

        add("clock");
        check("a clock has settings", [themeBox.visible, secondsBox.visible, secondsBox.checked], [false, true, false]);
        check("it has the theme's colour", [view.selectedColour.toString(), view.ownColour], ["#f8fafc", false]);
        check("the colour takes no more room than it needs", widgetColour.height <= widgetColour.implicitHeight, true);
        secondsBox.forceActiveFocus();
        input.keyClick(Qt.Key_Space, Qt.NoModifier, -1);
        check("the box turns the seconds on", [view.clockSeconds, secondsBox.checked], [true, true]);
        view.undo();
        check("undo is seen in the box", secondsBox.checked, false);
        view.redo();
        view.changeColour("#80ff0000");
        check("its own colour", view.ownColour, true);
        check("everything is saved", [view.save(), view.changed], [true, false]);
        Qt.exit(0);
    }

    // Goes on when `ready` says so: a dialogue fades in and out, and takes the keyboard until then.
    function next(ready: var, go: var): void {
        waiting.ready = ready;
        waiting.go = go;
        waiting.start();
    }

    TestEvent {
        id: input
    }

    Timer {
        id: waiting

        property var ready
        property var go

        interval: 50
        repeat: true
        onTriggered: {
            if (ready()) {
                stop();
                go();
            }
        }
    }

    Timer {
        interval: 50
        repeat: true
        running: true
        onTriggered: {
            if (window.active && view.layoutName === "Test") {
                running = false;
                window.script();
            }
        }
    }
}
