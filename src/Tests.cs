// Built and run by build.ps1 -Test, together with the rest of src. Every static method of
// Tests without parameters is one test.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Net;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Web.Script.Serialization;
using System.Windows.Automation;
using System.Windows.Forms;

namespace KnightSight
{
    static class Tests
    {
        static int Main()
        {
            Theme.Load();
            int passed = 0, failed = 0;
            foreach (var test in typeof(Tests).GetMethods(BindingFlags.NonPublic | BindingFlags.Static))
            {
                if (test.ReturnType != typeof(void) || test.GetParameters().Length > 0) continue;
                try
                {
                    test.Invoke(null, null);
                    passed++;
                }
                catch (TargetInvocationException e)
                {
                    failed++;
                    Console.WriteLine("FAIL " + test.Name + ": " + e.InnerException.Message);
                }
            }
            Console.WriteLine(passed + " passed, " + failed + " failed");
            return failed == 0 ? 0 : 1;
        }

        static void Same(object expected, object actual)
        {
            if (!Equals(expected, actual)) throw new Exception("expected " + expected + ", got " + actual);
        }

        static void True(bool condition, string what)
        {
            if (!condition) throw new Exception(what);
        }

        static Board BoardWith(params RectangleF[] marks)
        {
            var board = new Board();
            board.Toggle(true);
            foreach (var mark in marks) board.Add(Marks(mark), "note at " + mark.Location, "Tester");
            return board;
        }

        static Mark[] Marks(params RectangleF[] boxes) { return Array.ConvertAll(boxes, box => new Mark(box)); }

        static Dictionary<string, object> RoundOf(Board board, Size shot, float density)
        {
            using (var bmp = new Bitmap(shot.Width, shot.Height))
                return board.Seal(bmp, density, "Test window", new DateTime(2026, 11, 15, 13, 3, 12, DateTimeKind.Utc)).Fields;
        }

        static Dictionary<string, object> Field(Dictionary<string, object> round, int note)
        {
            return (Dictionary<string, object>)((IList)round["notes"])[note];
        }

        static Dictionary<string, object> MarkOf(Dictionary<string, object> note, int mark)
        {
            return (Dictionary<string, object>)((IList)note["marks"])[mark];
        }

        static Size PngSize(object base64)
        {
            using (var ms = new MemoryStream(Convert.FromBase64String((string)base64)))
            using (var image = Image.FromStream(ms))
                return image.Size;
        }

        static void NoteKeepsItsSpotWhenTheWindowMoves()
        {
            var spot = Spot.ToShare(new Point(150, 260), new Rectangle(100, 200, 800, 600), 1);
            Same(new PointF(50, 60), spot);
            var mark = new RectangleF(spot, new SizeF(30, 20));
            Same(new Rectangle(350, 460, 30, 20), Spot.ToScreen(mark, new Rectangle(300, 400, 800, 600), 1));
        }

        static void NoteKeepsItsOffsetWhenTheWindowIsResized()
        {
            var mark = new RectangleF(50, 60, 30, 20);
            Same(new Rectangle(150, 260, 30, 20), Spot.ToScreen(mark, new Rectangle(100, 200, 400, 300), 1));
            Same(new Rectangle(150, 260, 30, 20), Spot.ToScreen(mark, new Rectangle(100, 200, 1600, 900), 1));
        }

        static void NoteGrowsWithTheWindowOnADenserScreen()
        {
            var spot = Spot.ToShare(new Point(250, 260), new Rectangle(100, 200, 800, 600), 1.5f);
            Same(new PointF(100, 40), spot);
            var mark = new RectangleF(spot, new SizeF(20, 10));
            Same(new Rectangle(1200, 280, 40, 20), Spot.ToScreen(mark, new Rectangle(1000, 200, 1600, 1200), 2));
        }

        static void NoteOutsideTheShrunkShareIsNotShown()
        {
            True(Spot.Shows(new RectangleF(10, 10, 5, 5), new Rectangle(0, 0, 100, 100), 1), "a mark inside shows");
            True(!Spot.Shows(new RectangleF(150, 10, 5, 5), new Rectangle(0, 0, 100, 100), 1), "a mark right of the share is hidden");
            True(Spot.Shows(new RectangleF(90, 90, 40, 40), new Rectangle(0, 0, 100, 100), 1), "a mark reaching out of the share still shows");
        }

        static void CropAddsAMarginAndStaysInsideTheShot()
        {
            Same(new Rectangle(76, 76, 98, 68), Spot.Crop(new RectangleF(100, 100, 50, 20), new Size(800, 600), 1));
            Same(new Rectangle(0, 0, 54, 44), Spot.Crop(new RectangleF(0, 0, 30, 20), new Size(800, 600), 1));
            Same(new Rectangle(752, 556, 48, 44), Spot.Crop(new RectangleF(776, 580, 30, 30), new Size(800, 600), 1));
        }

        static void CropOfAPinIsABoxAroundIt()
        {
            Same(new Rectangle(280, 180, 240, 240), Spot.Crop(new RectangleF(400, 300, 0, 0), new Size(800, 600), 1));
            Same(new Rectangle(0, 0, 130, 130), Spot.Crop(new RectangleF(10, 10, 0, 0), new Size(800, 600), 1));
        }

        static void CropCountsTheMarginInShareUnits()
        {
            Same(new Rectangle(152, 152, 196, 136), Spot.Crop(new RectangleF(100, 100, 50, 20), new Size(1600, 1200), 2));
        }

        static void PinboardOpensOnlyWhileSharing()
        {
            var board = new Board();
            True(!board.Toggle(false), "stays closed while nothing is shared");
            True(board.Toggle(true), "opens while sharing");
            True(!board.Toggle(true), "a second toggle closes it");
        }

        static void ClosingThePinboardKeepsTheNotes()
        {
            var board = BoardWith(new RectangleF(1, 2, 3, 4));
            board.Toggle(true);
            True(!board.Open, "closed");
            Same(1, board.Notes.Count);
            board.Toggle(true);
            Same(1, board.Notes.Count);
        }

        static void ChoosingAnotherShareDropsTheUnsentNotes()
        {
            var board = BoardWith(new RectangleF(1, 2, 3, 4));
            board.Forget();
            Same(0, board.Notes.Count);
            True(!board.Open, "closed");
        }

        static void NumbersCountOnAcrossRounds()
        {
            var board = BoardWith(new RectangleF(1, 1, 5, 5), new RectangleF(2, 2, 5, 5));
            using (var bmp = new Bitmap(100, 100)) board.Send(board.Seal(bmp, 1, "t", DateTime.UtcNow));
            Same(0, board.Notes.Count);
            True(!board.Open, "sending closes the pinboard");
            board.Toggle(true);
            Same(3, board.Add(Marks(new RectangleF(3, 3, 0, 0)), "third", "").Number);
        }

        static void NothingSentYetAnswersRoundZero()
        {
            var answer = new Board().Answer(false);
            Same(1, answer.Count);
            Same(0, answer["round"]);
        }

        static void SentRoundIsHandedOutOnceAsUnread()
        {
            var board = BoardWith(new RectangleF(10, 10, 20, 20));
            using (var bmp = new Bitmap(100, 100)) board.Send(board.Seal(bmp, 1, "t", DateTime.UtcNow));
            True(board.Answer(true).ContainsKey("notes"), "the first unread answer brings the notes");
            var again = board.Answer(true);
            Same(1, again.Count);
            Same(1, again["round"]);
            True(board.Answer(false).ContainsKey("notes"), "asking without unread brings the round again");
        }

        static void InFolder(Action<string> test)
        {
            var folder = Path.Combine(Path.GetTempPath(), "knightsight-" + Guid.NewGuid().ToString("N"));
            try { test(folder); }
            finally { if (Directory.Exists(folder)) Directory.Delete(folder, true); }
        }

        static Dictionary<string, object> SendTo(Board board, bool approved = false, string text = "Cut off")
        {
            board.Add(Marks(new RectangleF(10, 10, 20, 20)), text, "Junker");
            Round round;
            using (var bmp = new Bitmap(100, 100)) round = board.Seal(bmp, 1, "t", DateTime.UtcNow, approved);
            board.Send(round);
            return round.Fields;
        }

        static void SentRoundWaitsForTheAssistantAcrossARestart()
        {
            InFolder(folder =>
            {
                var json = new JavaScriptSerializer { MaxJsonLength = int.MaxValue };
                var sent = json.Serialize(SendTo(new Board(folder), true));
                var waiting = new Board(folder).Answer(true, true);
                Same("Cut off", Field(waiting, 0)["text"]);
                Same(sent, json.Serialize(waiting));
            });
        }

        static void RoundWaitsOnDiskUntilTheAssistantConfirmsIt()
        {
            InFolder(folder =>
            {
                var board = new Board(folder);
                SendTo(board);
                True(board.Answer(true, true).ContainsKey("notes"), "handed out");
                True(new Board(folder).Answer(true, true).ContainsKey("notes"), "still there after a restart");
                board.Confirm(1);
                Same(1, new Board(folder).Answer(true, true).Count);
            });
        }

        static void UnconfirmedRoundIsHandedOutAgain()
        {
            InFolder(folder =>
            {
                var board = new Board(folder);
                SendTo(board);
                board.Answer(true, true);
                True(board.Answer(true, true).ContainsKey("notes"), "an answer lost on the way comes again");
                board.Confirm(1);
                var after = board.Answer(true, true);
                Same(1, after.Count);
                Same(1, after["round"]);
            });
        }

        static void RoundIsDroppedOnceHandedOutWhenTheAssistantDoesNotConfirm()
        {
            InFolder(folder =>
            {
                var board = new Board(folder);
                SendTo(board);
                board.Answer(true);
                Same(1, new Board(folder).Answer(true).Count);
            });
        }

        static void RoundsSentBeforeAnyIsFetchedWaitInTurn()
        {
            InFolder(folder =>
            {
                var board = new Board(folder);
                SendTo(board, text: "first");
                SendTo(board, text: "second");
                var restarted = new Board(folder);
                var first = restarted.Answer(true, true);
                Same(1, first["round"]);
                Same("first", Field(first, 0)["text"]);
                restarted.Confirm(1);
                var second = restarted.Answer(true, true);
                Same(2, second["round"]);
                Same("second", Field(second, 0)["text"]);
            });
        }

        static void RoundsCountOnFromTheOneThatWaited()
        {
            InFolder(folder =>
            {
                SendTo(new Board(folder));
                var board = new Board(folder);
                SendTo(board);
                board.Confirm(1);
                Same(2, board.Answer(true, true)["round"]);
            });
        }

        static void RoundInTheEarlierFileIsHandedOutAndConfirmed()
        {
            InFolder(folder =>
            {
                Directory.CreateDirectory(folder);
                var file = Path.Combine(folder, "round.json");
                File.WriteAllText(file, "{\"round\":4,\"title\":\"t\",\"notes\":[]}");
                var board = new Board(folder);
                Same(4, board.Answer(true, true)["round"]);
                board.Confirm(4);
                True(!File.Exists(file), "the confirmed round leaves the disk");
            });
        }

        static void UnreadableRoundFileCountsAsNothingSent()
        {
            InFolder(folder =>
            {
                Directory.CreateDirectory(folder);
                File.WriteAllText(Path.Combine(folder, "round.json"), "{not json");
                Same(0, new Board(folder).Answer(false)["round"]);
            });
        }

        static void PinnedNoteIsBackAfterARestart()
        {
            InFolder(folder =>
            {
                var element = new Target { Type = "button", Name = "Save", Path = "window \"Notes\" > button \"Save\"", Shown = "Schaltfläche „Save“", Own = "Schaltfläche „Save“" };
                new Board(folder).Add(new[] { new Mark(new RectangleF(10.5f, 20, 30, 40), element), new Mark(new RectangleF(5, 6, 0, 0)) }, "Why two?", "Junker");
                var notes = new Board(folder).Notes;
                Same(1, notes.Count);
                var note = notes[0];
                Same(1, note.Number);
                Same("Why two?", note.Text);
                Same("Junker", note.Author);
                Same(new RectangleF(10.5f, 20, 30, 40), note.Marks[0].Box);
                Same("window \"Notes\" > button \"Save\"", note.Marks[0].Element.Path);
                Same("Schaltfläche „Save“", note.Marks[0].Element.Shown);
                True(note.Marks[1].Pin && note.Marks[1].Element == null, "the pin comes back as a pin");
            });
        }

        static void EditedNoteIsKeptAsEdited()
        {
            InFolder(folder =>
            {
                var board = new Board(folder);
                var note = board.Add(Marks(new RectangleF(1, 2, 3, 4)), "first", "");
                board.Update(note, Marks(new RectangleF(5, 6, 7, 8)), "second", "Junker");
                var back = new Board(folder).Notes[0];
                Same("second", back.Text);
                Same("Junker", back.Author);
                Same(new RectangleF(5, 6, 7, 8), back.Marks[0].Box);
            });
        }

        static void DeletedNoteStaysGoneAfterARestart()
        {
            InFolder(folder =>
            {
                var board = new Board(folder);
                var gone = board.Add(Marks(new RectangleF(1, 2, 3, 4)), "gone", "");
                board.Add(Marks(new RectangleF(1, 2, 3, 4)), "kept", "");
                board.Remove(gone);
                var notes = new Board(folder).Notes;
                Same(1, notes.Count);
                Same("kept", notes[0].Text);
            });
        }

        static void SentNotesLeaveThePinboardForGood()
        {
            InFolder(folder =>
            {
                SendTo(new Board(folder));
                Same(0, new Board(folder).Notes.Count);
            });
        }

        static void NumbersCountOnFromTheNotesThatCameBack()
        {
            InFolder(folder =>
            {
                var board = new Board(folder);
                board.Add(Marks(new RectangleF(1, 2, 3, 4)), "one", "");
                board.Add(Marks(new RectangleF(1, 2, 3, 4)), "two", "");
                Same(3, new Board(folder).Next);
            });
        }

        static void NotesFromLastTimeStayForTheFirstShare()
        {
            InFolder(folder =>
            {
                new Board(folder).Add(Marks(new RectangleF(1, 2, 3, 4)), "from last time", "");
                var board = new Board(folder);
                True(board.Restored, "the panel can tell they are from last time");
                board.Forget();
                Same(1, board.Notes.Count);
                True(!board.Restored, "the share chosen now owns them");
                board.Forget();
                Same(0, board.Notes.Count);
                Same(0, new Board(folder).Notes.Count);
            });
        }

        static void UnreadableNotesFileStartsAnEmptyPinboard()
        {
            InFolder(folder =>
            {
                Directory.CreateDirectory(folder);
                File.WriteAllText(Path.Combine(folder, "notes.json"), "{\"notes\": [{\"number\": \"x\"}]}");
                var board = new Board(folder);
                Same(0, board.Notes.Count);
                True(!board.Restored, "nothing to bring back");
            });
        }

        static void PortIsTakenOnceAnotherProgramLetsItGo()
        {
            var holder = new System.Net.Sockets.TcpListener(IPAddress.Loopback, 0);
            holder.Start();
            int port = ((IPEndPoint)holder.LocalEndpoint).Port;
            var served = new System.Threading.ManualResetEventSlim();
            new System.Threading.Thread(() => Panel.Listen(port, TimeSpan.FromMilliseconds(50), stream => served.Set())) { IsBackground = true }.Start();
            System.Threading.Thread.Sleep(200);
            holder.Stop();
            var until = DateTime.UtcNow.AddSeconds(5);
            while (!served.IsSet && DateTime.UtcNow < until)
            {
                try { using (new System.Net.Sockets.TcpClient("127.0.0.1", port)) served.Wait(500); }
                catch (System.Net.Sockets.SocketException) { System.Threading.Thread.Sleep(50); }
            }
            True(served.IsSet, "the panel answers on the port once it is free");
        }

        static void RoundCountsAsFetchedOnceHandedOut()
        {
            var board = BoardWith(new RectangleF(10, 10, 20, 20));
            using (var bmp = new Bitmap(100, 100)) board.Send(board.Seal(bmp, 1, "t", DateTime.UtcNow));
            True(!board.Fetched, "not fetched before the first answer");
            board.Answer(true);
            True(board.Fetched, "fetched after it");
        }

        static void RoundDescribesEachNoteInPictureCoordinates()
        {
            var board = BoardWith();
            board.Add(Marks(new RectangleF(100, 50, 40, 30)), "Cut off", "Junker");
            board.Add(Marks(new RectangleF(300, 200, 0, 0)), "Why?", "Junker");
            var round = RoundOf(board, new Size(800, 600), 1);
            Same(1, round["round"]);
            Same("2026-11-15T13:03:12Z", round["sent"]);
            Same("Test window", round["title"]);
            Same(800, round["width"]);
            Same(600, round["height"]);
            var bug = Field(round, 0);
            Same(1, bug["number"]);
            True(!bug.ContainsKey("kind"), "a note has no kind");
            Same("Cut off", bug["text"]);
            Same("Junker", bug["author"]);
            True(!bug.ContainsKey("x"), "the place belongs to the marks");
            var box = MarkOf(bug, 0);
            Same("1", box["label"]);
            Same(100, box["x"]);
            Same(50, box["y"]);
            Same(40, box["width"]);
            Same(30, box["height"]);
            True(!box.ContainsKey("pin"), "a box is no pin");
            var question = Field(round, 1);
            var pin = MarkOf(question, 0);
            Same("2", pin["label"]);
            Same(true, pin["pin"]);
            Same(300, pin["x"]);
            True(!pin.ContainsKey("width"), "a pin has no size");
        }

        static void RoundOfALargeShareScalesLikeLook()
        {
            var board = BoardWith(new RectangleF(1000, 500, 200, 100));
            var round = RoundOf(board, new Size(3136, 2000), 1);
            Same(1568, round["width"]);
            Same(1000, round["height"]);
            Same(new Size(1568, 1000), PngSize(round["image"]));
            var note = MarkOf(Field(round, 0), 0);
            Same(500, note["x"]);
            Same(250, note["y"]);
            Same(100, note["width"]);
            Same(new Size(248, 148), PngSize(note["image"]));
        }

        static void RoundOfAWindowOnADenseScreenCountsInItsPixels()
        {
            var board = BoardWith(new RectangleF(100, 50, 40, 30));
            var note = MarkOf(Field(RoundOf(board, new Size(1200, 900), 1.5f), 0), 0);
            Same(150, note["x"]);
            Same(75, note["y"]);
            Same(60, note["width"]);
        }

        static void RoundSurvivesTheJsonSerializer()
        {
            var board = BoardWith(new RectangleF(10, 10, 20, 20));
            var json = new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.Serialize(RoundOf(board, new Size(100, 100), 1));
            True(json.Contains("\"label\":\"1\""), json.Substring(0, Math.Min(200, json.Length)));
        }

        static void SavedPageShowsTheNotesEscaped()
        {
            var board = BoardWith();
            board.Add(Marks(new RectangleF(10, 10, 20, 20)), "<b>Too</b> & wide", "Junker");
            string page;
            using (var bmp = new Bitmap(100, 100)) page = Board.Page(board.Seal(bmp, 1, "A <window>", DateTime.UtcNow));
            True(page.Contains("&lt;b&gt;Too&lt;/b&gt; &amp; wide"), "the note text is escaped");
            True(page.Contains("A &lt;window&gt;"), "the title is escaped");
            True(page.Contains("data:image/png;base64,"), "the pictures are inside the page");
            True(!page.Contains("<b>Too"), "no raw markup from the note");
        }

        static void SingleMarkIsLabelledWithItsNumber()
        {
            Same("3", Note.Label(3, 0, 1));
        }

        static void SeveralMarksAreLabelledWithLetters()
        {
            Same("3a", Note.Label(3, 0, 2));
            Same("3b", Note.Label(3, 1, 2));
            Same("12z", Note.Label(12, 25, 26));
        }

        static void NoteTakesUpToTwentySixMarks()
        {
            var marks = new List<Mark>();
            for (int i = 0; i < 25; i++) True(Note.AddMark(marks, new Mark(new RectangleF(i, i, 0, 0))), "mark " + (i + 1) + " fits");
            True(Note.AddMark(marks, new Mark(new RectangleF(50, 50, 10, 10))), "the twenty-sixth fits");
            True(!Note.AddMark(marks, new Mark(new RectangleF(60, 60, 0, 0))), "a twenty-seventh does not");
            Same(26, marks.Count);
        }

        static void LastMarkOfANoteStays()
        {
            var marks = new List<Mark>(Marks(new RectangleF(1, 1, 0, 0)));
            True(!Note.RemoveMark(marks, 0), "the only mark stays");
            Same(1, marks.Count);
            marks.Add(new Mark(new RectangleF(5, 5, 10, 10)));
            True(Note.RemoveMark(marks, 0), "one of two goes");
            Same(new RectangleF(5, 5, 10, 10), marks[0].Box);
        }

        static void RoundGivesEachMarkItsOwnLabelAndCrop()
        {
            var board = BoardWith();
            board.Add(Marks(new RectangleF(100, 50, 40, 30), new RectangleF(300, 200, 0, 0)), "Two spots", "Junker");
            var note = Field(RoundOf(board, new Size(800, 600), 1), 0);
            Same(2, ((IList)note["marks"]).Count);
            var box = MarkOf(note, 0);
            Same("1a", box["label"]);
            Same(40, box["width"]);
            Same(new Size(88, 78), PngSize(box["image"]));
            var pin = MarkOf(note, 1);
            Same("1b", pin["label"]);
            Same(true, pin["pin"]);
            Same(new Size(240, 240), PngSize(pin["image"]));
        }

        static void SavedPageShowsEveryCropWithItsLabel()
        {
            var board = BoardWith();
            board.Add(Marks(new RectangleF(10, 10, 20, 20), new RectangleF(60, 60, 0, 0)), "Both", "");
            string page;
            using (var bmp = new Bitmap(100, 100)) page = Board.Page(board.Seal(bmp, 1, "t", DateTime.UtcNow));
            True(page.Contains(">1a<") && page.Contains(">1b<"), "both labels are on the page");
            Same(3, page.Split(new[] { "data:image/png;base64," }, StringSplitOptions.None).Length - 1);
        }

        static Part Node(string type, string name, int parent, int layer, int x, int y, int width, int height)
        {
            return new Part { Type = type, Local = "", Name = name, Parent = parent, Layer = layer, Box = new Rectangle(x, y, width, height) };
        }

        // A Notepad window with its File menu open above it.
        static List<Part> Notepad()
        {
            return new List<Part>
            {
                Node("menu", "File", -1, 0, 10, 40, 200, 300),
                Node("menu item", "Save", 0, 0, 12, 80, 196, 24),
                Node("window", "notes.txt - Notepad", -1, 1, 0, 0, 800, 600),
                Node("pane", "", 2, 1, 0, 30, 800, 570),
                Node("menu bar", "Application", 3, 1, 0, 30, 800, 24),
                Node("menu item", "Edit", 4, 1, 50, 30, 40, 24),
                Node("document", "Text editor", 3, 1, 0, 54, 800, 546),
                Node("pane", "", 6, 1, 0, 54, 800, 546),
                Node("button", "", 7, 1, 780, 54, 20, 20),
            };
        }

        static void SmallestElementUnderThePointerIsFound()
        {
            var parts = Notepad();
            Same(5, ControlTree.At(parts, new Point(60, 35)));
            Same(4, ControlTree.At(parts, new Point(500, 35)));
            Same(8, ControlTree.At(parts, new Point(790, 60)));
        }

        // Chromium reports the cards and sections of a page only in the raw view of UI Automation.
        static void CardsLeftOutOfTheControlViewCanBeMarked()
        {
            True(ControlTree.Markable(false, ControlType.Group), "a card");
            True(ControlTree.Markable(true, ControlType.Button), "a button");
            True(ControlTree.Markable(true, ControlType.Text), "a text the control view shows");
        }

        static void LabelInsideAControlIsLeftToTheControl()
        {
            True(!ControlTree.Markable(false, ControlType.Text), "the words on a link");
        }

        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WindowClass c);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string cls, string title, uint style, int x, int y, int width, int height, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr param);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr GetModuleHandleW(string name);
        [DllImport("kernel32.dll", CharSet = CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr module, string name);

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct WindowClass
        {
            public uint Style;
            public IntPtr Proc;
            public int ClassExtra, WindowExtra;
            public IntPtr Instance, Icon, Cursor, Background;
            public string Menu, Name;
        }

        // A window of the class Chromium draws a page into, with a button on the page. The class
        // stays registered for the rest of the run, so a second call finds it there.
        static IntPtr ChromiumPage(IntPtr parent)
        {
            var c = new WindowClass { Proc = GetProcAddress(GetModuleHandleW("user32.dll"), "DefWindowProcW"), Instance = GetModuleHandleW(null), Name = "Chrome_RenderWidgetHostHWND" };
            RegisterClassW(ref c);
            const uint childShown = 0x50000000;
            var page = CreateWindowExW(0, c.Name, "Chrome Legacy Window", childShown, 0, 0, 260, 160, parent, IntPtr.Zero, c.Instance, IntPtr.Zero);
            CreateWindowExW(0, "BUTTON", "Back up now", childShown, 20, 20, 120, 30, page, IntPtr.Zero, c.Instance, IntPtr.Zero);
            return page;
        }

        static IntPtr WindowWithAPage()
        {
            var form = new Form { StartPosition = FormStartPosition.Manual, Location = new Point(80, 80), Size = new Size(340, 240) };
            var frame = new System.Windows.Forms.Panel { Dock = DockStyle.Fill };
            form.Controls.Add(frame);
            form.Show();
            ChromiumPage(frame.Handle);
            return form.Handle;
        }

        // A plain window shows its children to UI Automation, so its page is reached twice.
        static IntPtr PlainWindowWithAPage()
        {
            const uint shown = 0x10000000;
            var window = CreateWindowExW(0, "STATIC", "Plain", shown, 440, 80, 340, 240, IntPtr.Zero, IntPtr.Zero, GetModuleHandleW(null), IntPtr.Zero);
            ChromiumPage(window);
            return window;
        }

        [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
        [DllImport("user32.dll")] static extern bool PostThreadMessage(uint thread, uint msg, IntPtr w, IntPtr l);

        // UI Automation asks a window for its parts on the window's own thread, so the window
        // gets one that keeps its messages moving, as another program's would.
        static void Beside(Func<IntPtr> make, Action<IntPtr> test)
        {
            var ready = new System.Threading.ManualResetEvent(false);
            var window = IntPtr.Zero;
            uint thread = 0;
            var ui = new System.Threading.Thread(() =>
            {
                thread = GetCurrentThreadId();
                window = make();
                ready.Set();
                Application.Run();
            });
            ui.SetApartmentState(System.Threading.ApartmentState.STA);
            ui.Start();
            ready.WaitOne();
            try { test(window); }
            finally
            {
                const uint quit = 0x0012;
                PostThreadMessage(thread, quit, IntPtr.Zero, IntPtr.Zero);
                ui.Join();
            }
        }

        static void PageOfAChromiumWindowIsFoundBelowItsFrame()
        {
            Beside(WindowWithAPage, window =>
            {
                var pages = Win.Pages(window);
                Same(1, pages.Count);
                Same("Chrome_RenderWidgetHostHWND", Win.Class(pages[0]));
            });
        }

        static void ElementOnAPageItsWindowHidesCanBeMarked()
        {
            Beside(WindowWithAPage, window =>
            {
                var parts = ControlTree.Parts(new List<IntPtr> { window });
                Same(1, parts.FindAll(p => p.Name == "Back up now").Count);
            });
        }

        static void ElementOnAPageItsWindowHidesIsLookedAt()
        {
            Beside(WindowWithAPage, window =>
            {
                var found = ControlTree.Read(new List<IntPtr> { window }, Win.Bounds(window), 1);
                Same(1, found.FindAll(e => e.Name == "Back up now").Count);
            });
        }

        static void ElementReachedThroughTheWindowAndItsPageIsMarkedOnce()
        {
            Beside(PlainWindowWithAPage, window =>
            {
                var parts = ControlTree.Parts(new List<IntPtr> { window });
                Same(1, parts.FindAll(p => p.Name == "Back up now").Count);
            });
        }

        static void ElementReachedThroughTheWindowAndItsPageIsLookedAtOnce()
        {
            Beside(PlainWindowWithAPage, window =>
            {
                var found = ControlTree.Read(new List<IntPtr> { window }, Win.Bounds(window), 1);
                Same(1, found.FindAll(e => e.Name == "Back up now").Count);
            });
        }

        static void OpenMenuComesBeforeTheWindowUnderIt()
        {
            Same(1, ControlTree.At(Notepad(), new Point(100, 90)));
        }

        static void OfTwoElementsTheSameSizeTheDeeperOneIsFound()
        {
            Same(7, ControlTree.At(Notepad(), new Point(400, 300)));
        }

        static void PointOutsideEveryElementFindsNothing()
        {
            Same(-1, ControlTree.At(Notepad(), new Point(900, 900)));
        }

        static void WalkingUpSkipsAnElementOfTheSameSize()
        {
            var parts = Notepad();
            Same(7, ControlTree.Up(parts, 8));
            Same(3, ControlTree.Up(parts, 7));
            Same(-1, ControlTree.Up(parts, 2));
            Same(-1, ControlTree.Up(parts, 0));
        }

        static void WalkingDownReturnsTowardsTheFirstElementFound()
        {
            var parts = Notepad();
            Same(7, ControlTree.Down(parts, 8, 3));
            Same(8, ControlTree.Down(parts, 8, 7));
            Same(8, ControlTree.Down(parts, 8, 8));
        }

        static void PathNamesTheWindowAndTheNamedStepsDownToTheElement()
        {
            var target = ControlTree.Describe(Notepad(), 5);
            Same("menu item", target.Type);
            Same("Edit", target.Name);
            Same("window \"notes.txt - Notepad\" > menu bar \"Application\" > menu item \"Edit\"", target.Path);
        }

        static void NamelessElementGoesByItsType()
        {
            Same("window \"notes.txt - Notepad\" > document \"Text editor\" > button", ControlTree.Describe(Notepad(), 8).Path);
        }

        static void PathInAMenuStartsAtTheMenu()
        {
            Same("menu \"File\" > menu item \"Save\"", ControlTree.Describe(Notepad(), 1).Path);
        }

        static void StepThatRepeatsTheNameAboveItIsLeftOut()
        {
            var parts = new List<Part>
            {
                Node("window", "Quest Log", -1, 0, 0, 0, 900, 700),
                Node("pane", "Quest Log", 0, 0, 0, 30, 900, 670),
                Node("document", "Quest Log", 1, 0, 0, 30, 900, 670),
                Node("button", "Add", 2, 0, 800, 80, 60, 36),
            };
            Same("window \"Quest Log\" > button \"Add\"", ControlTree.Describe(parts, 3).Path);
        }

        static void LongPathKeepsTheWindowAndTheStepsNearestTheElement()
        {
            var parts = new List<Part> { Node("window", "Deep", -1, 0, 0, 0, 900, 900) };
            for (int i = 1; i <= 7; i++) parts.Add(Node("group", "Level " + i, i - 1, 0, i, i, 900 - 2 * i, 900 - 2 * i));
            Same("window \"Deep\" > group \"Level 4\" > group \"Level 5\" > group \"Level 6\" > group \"Level 7\"", ControlTree.Describe(parts, 7).Path);
        }

        static void ShownPathUsesTheWordsOfThePersonsWindows()
        {
            var parts = new List<Part> { Node("window", "Editor", -1, 0, 0, 0, 400, 300), Node("button", "Speichern", 0, 0, 10, 10, 80, 24) };
            parts[0].Local = "Fenster";
            parts[1].Local = "Schaltfläche";
            var target = ControlTree.Describe(parts, 1);
            Same("Fenster " + Say.Quote("Editor") + " > Schaltfläche " + Say.Quote("Speichern"), target.Shown);
            Same("Schaltfläche " + Say.Quote("Speichern"), target.Own);
            Same("window \"Editor\" > button \"Speichern\"", target.Path);
        }

        static void ControlTypesReadAsWords()
        {
            Same("menu item", ControlTree.TypeName(ControlType.MenuItem));
            Same("button", ControlTree.TypeName(ControlType.Button));
            Same("split button", ControlTree.TypeName(ControlType.SplitButton));
            Same("element", ControlTree.TypeName(null));
        }

        static Target SaveButton()
        {
            return new Target { Type = "button", Name = "Save", Path = "window \"Quest Log\" > button \"Save\"", Shown = "button \"Save\" in Quest Log", Own = "button \"Save\"" };
        }

        static void RoundNamesTheElementAMarkSitsOn()
        {
            var board = BoardWith();
            board.Add(new[] { new Mark(new RectangleF(100, 50, 40, 30), SaveButton()), new Mark(new RectangleF(300, 200, 60, 20)) }, "Does nothing", "Junker");
            var note = Field(RoundOf(board, new Size(800, 600), 1), 0);
            var element = (Dictionary<string, object>)MarkOf(note, 0)["element"];
            Same("button", element["type"]);
            Same("Save", element["name"]);
            Same("window \"Quest Log\" > button \"Save\"", element["path"]);
            Same(40, MarkOf(note, 0)["width"]);
            True(!MarkOf(note, 1).ContainsKey("element"), "an area names no element");
        }

        static void ElementOfAMarkSurvivesTheJsonSerializer()
        {
            var board = BoardWith();
            board.Add(new[] { new Mark(new RectangleF(10, 10, 20, 20), SaveButton()) }, "Bigger", "");
            var json = new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.Serialize(RoundOf(board, new Size(100, 100), 1));
            True(json.Contains("\"element\":{\"type\":\"button\",\"name\":\"Save\",\"path\":"), json.Substring(json.IndexOf("\"marks\""), 200));
        }

        static void SavedPageSaysWhichElementEachMarkSitsOn()
        {
            var board = BoardWith();
            board.Add(new[] { new Mark(new RectangleF(10, 10, 20, 20), SaveButton()), new Mark(new RectangleF(60, 60, 0, 0)) }, "Does nothing", "");
            board.Add(new[] { new Mark(new RectangleF(40, 40, 10, 10), SaveButton()) }, "Bigger", "");
            string page;
            using (var bmp = new Bitmap(100, 100)) page = Board.Page(board.Seal(bmp, 1, "t", DateTime.UtcNow));
            True(page.Contains("<figcaption>1a, button &quot;Save&quot; in Quest Log</figcaption>"), "the label carries the element");
            True(page.Contains("<figcaption>1b</figcaption>"), "a pin keeps its bare label");
            True(page.Contains("<p class=\"meta\">button &quot;Save&quot; in Quest Log</p>"), "a single mark names its element under the picture");
        }

        static void NoteCardSaysWhereItsMarksSit()
        {
            var element = new Mark(new RectangleF(10, 10, 20, 20), SaveButton());
            var pin = new Mark(new RectangleF(5, 5, 0, 0));
            var box = new Mark(new RectangleF(1, 1, 160, 40));
            Same("button \"Save\" in Quest Log", Mark.Describe(new[] { element }));
            Same(Say.PinSpot, Mark.Describe(new[] { pin }));
            Same(Say.AreaSpot(new SizeF(160, 40)), Mark.Describe(new[] { box }));
            Same(Say.Spots(3) + ": button \"Save\", " + Say.PinSpot + ", " + Say.AreaSpot(new SizeF(160, 40)), Mark.Describe(new[] { element, pin, box }));
        }

        static void AppIconKeepsAirAroundTheMark()
        {
            using (var icon = Logo.RenderIcon(256))
            {
                int air = (int)(256 * Logo.IconMargin) - 1;
                for (int i = 0; i < 256; i++)
                    for (int j = 0; j < air; j++)
                        foreach (var p in new[] { new Point(i, j), new Point(j, i), new Point(i, 255 - j), new Point(255 - j, i) })
                            if (icon.GetPixel(p.X, p.Y).A != 0) throw new Exception("ink at " + p);
            }
        }

        static void TaskbarIconHoldsEverySizeOfTheLogo()
        {
            var folder = Path.Combine(Path.GetTempPath(), "KnightSightTests-" + Guid.NewGuid().ToString("N"));
            try
            {
                var path = Taskbar.WriteIcon(folder);
                Same(Path.Combine(folder, "KnightSight.ico"), path);
                var file = File.ReadAllBytes(path);
                int[] sizes = { 16, 24, 32, 48, 64, 256 };
                Same(sizes.Length, (int)BitConverter.ToUInt16(file, 4));
                for (int i = 0; i < sizes.Length; i++) Same((byte)(sizes[i] % 256), file[6 + 16 * i]);
                // The way the shell reads it, since System.Drawing skips the 256 pixel frame.
                foreach (var size in new[] { 16, 32, 256 })
                {
                    var handle = LoadImage(IntPtr.Zero, path, 1, size, size, 0x10);
                    True(handle != IntPtr.Zero, "no icon at " + size);
                    using (var icon = Icon.FromHandle(handle)) Same(size, icon.Width);
                    Native.DestroyIcon(handle);
                }
                var written = File.GetLastWriteTimeUtc(path);
                File.SetLastWriteTimeUtc(path, written.AddHours(-1));
                Taskbar.WriteIcon(folder);
                Same(written.AddHours(-1), File.GetLastWriteTimeUtc(path));
            }
            finally { Directory.Delete(folder, true); }
        }

        static void PanelNamesItsAppCommandAndIconToTheTaskbar()
        {
            using (var form = new Form())
            {
                Taskbar.Claim(form.Handle, @"C:\icons\KnightSight.ico");
                Same(Taskbar.AppId, Property(form.Handle, Taskbar.Id));
                Same("\"" + Application.ExecutablePath + "\"", Property(form.Handle, Taskbar.RelaunchCommand));
                Same("KnightSight", Property(form.Handle, Taskbar.RelaunchName));
                Same(@"C:\icons\KnightSight.ico,0", Property(form.Handle, Taskbar.RelaunchIcon));
                Taskbar.Release(form.Handle);
                Same(null, Property(form.Handle, Taskbar.Id));
                Same(null, Property(form.Handle, Taskbar.RelaunchIcon));
            }
        }

        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadImage(IntPtr instance, string name, uint type, int width, int height, uint load);

        static string Property(IntPtr window, uint id)
        {
            var store = Taskbar.Store(window);
            var key = Taskbar.Key(id);
            Native.PROPVARIANT value;
            store.GetValue(ref key, out value);
            var text = value.vt == 31 ? Marshal.PtrToStringUni(value.pointer) : null;
            Native.PropVariantClear(ref value);
            Marshal.ReleaseComObject(store);
            return text;
        }

        static void ExeCarriesTheVersionThePanelShows()
        {
            var info = FileVersionInfo.GetVersionInfo(Assembly.GetEntryAssembly().Location);
            Same(About.Version, info.ProductVersion);
            Same(About.Version, info.FileVersion);
            Same("KnightSight", info.ProductName);
        }

        static void PinboardStartsWithMarking()
        {
            Same(Tool.Mark, new Pinboard(new Board(), 1).Bar.Tool);
        }

        static void KeysPickTheTool()
        {
            var pinboard = new Pinboard(new Board(), 1);
            True(pinboard.Key(Keys.P), "P is taken");
            Same(Tool.Pin, pinboard.Bar.Tool);
            pinboard.Key(Keys.B);
            Same(Tool.Area, pinboard.Bar.Tool);
            pinboard.Key(Keys.N);
            Same(Tool.Mark, pinboard.Bar.Tool);
            True(!pinboard.Key(Keys.Control | Keys.P), "Ctrl+P is left alone");
            Same(Tool.Mark, pinboard.Bar.Tool);
        }

        static void EscapePutsTheToolDownAndKeepsThePinboard()
        {
            var pinboard = new Pinboard(new Board(), 1);
            bool closed = false;
            pinboard.Closed = () => closed = true;
            True(pinboard.Key(Keys.Escape), "Escape is taken");
            Same(Tool.None, pinboard.Bar.Tool);
            pinboard.Key(Keys.Escape);
            True(!closed, "the pinboard stays open");
        }

        static void PickingTheChosenToolAgainPutsItDown()
        {
            var pinboard = new Pinboard(new Board(), 1);
            pinboard.Key(Keys.N);
            Same(Tool.None, pinboard.Bar.Tool);
            pinboard.Key(Keys.P);
            Same(Tool.Pin, pinboard.Bar.Tool);
        }

        static void NewNoteTakesAPictureOfTheShareAsItIsPinned()
        {
            var board = new Board();
            board.Toggle(true);
            var pinboard = new Pinboard(board, 1);
            int taken = 0;
            pinboard.Picture = () => { taken++; return Filled(Color.Red); };
            try
            {
                pinboard.Follow(new Rectangle(0, 0, 400, 300), 1);
                pinboard.Key(Keys.P);
                pinboard.Pressed(new MouseEventArgs(MouseButtons.Left, 1, 50, 50, 0));
                pinboard.Released(new MouseEventArgs(MouseButtons.Left, 1, 50, 50, 0));
                Same(1, taken);
            }
            finally { pinboard.Hide(); }
        }

        static void ArrowsWalkOnlyWhileAnElementIsLit()
        {
            True(!new Pinboard(new Board(), 1).Key(Keys.Up), "nothing to walk from");
        }

        static void BarOffersTheColoursOfTheWebPinboard()
        {
            Same("blue orange yellow green pink violet grey", string.Join(" ", BarColour.Names));
            Same(Color.FromArgb(255, 126, 182), BarColour.Of("pink"));
            True(BarColour.Of("grey").IsEmpty, "grey is the theme's card");
            True(BarColour.Of("plaid").IsEmpty, "an unknown name leaves the bar plain");
            Same(BarColour.Names.Length, Say.Colours.Length);
        }

        static void BarWearsTheColourPicked()
        {
            var bar = new Pinboard(new Board(), 1).Bar;
            bar.Wear("green");
            Same("green", bar.Colour);
            Same(Color.FromArgb(66, 190, 101), bar.BackColor);
            bar.Wear("grey");
            Same(Theme.Surface, bar.BackColor);
        }

        // WCAG's contrast ratio, from 1 for the same colour to 21 for black on white.
        static double Contrast(Color a, Color b)
        {
            Func<Color, double> light = c =>
            {
                Func<int, double> channel = v => { double s = v / 255.0; return s <= 0.03928 ? s / 12.92 : Math.Pow((s + 0.055) / 1.055, 2.4); };
                return 0.2126 * channel(c.R) + 0.7152 * channel(c.G) + 0.0722 * channel(c.B);
            };
            double x = light(a), y = light(b);
            return (Math.Max(x, y) + 0.05) / (Math.Min(x, y) + 0.05);
        }

        static void SelectedToolStandsOutCalmlyOnEveryBarColour()
        {
            bool dark = Theme.Dark;
            try
            {
                foreach (var night in new[] { false, true })
                {
                    Theme.Use(night);
                    foreach (var name in BarColour.Names)
                    {
                        var tint = BarColour.Of(name);
                        Color fill, ring, ink;
                        SoftButton.SelectedLook(tint, out fill, out ring, out ink);
                        var where = name + (night ? " in dark" : " in light");
                        True(Contrast(ring, fill) >= 3, "the ring shows on " + where + ": " + Contrast(ring, fill).ToString("0.0"));
                        True(Contrast(ink, fill) >= 4.5, "the label reads on " + where + ": " + Contrast(ink, fill).ToString("0.0"));
                        True(Math.Max(fill.R, Math.Max(fill.G, fill.B)) > 60, "no black fill on " + where);
                        var plain = tint.IsEmpty ? Theme.Surface2 : SoftButton.Plain(tint);
                        True(fill != plain, "selected differs from the others on " + where);
                    }
                }
            }
            finally { Theme.Use(dark); }
        }

        static void ApprovalTravelsAsAFlagEvenWithoutNotes()
        {
            var board = BoardWith();
            Dictionary<string, object> round;
            using (var bmp = new Bitmap(100, 100)) round = board.Seal(bmp, 1, "Preview", DateTime.UtcNow, true, true).Fields;
            Same(true, round["approved"]);
            Same(0, ((IList)round["notes"]).Count);
        }

        static void RoundWithoutApprovalCarriesNoFlag()
        {
            True(!RoundOf(BoardWith(new RectangleF(1, 1, 5, 5)), new Size(100, 100), 1).ContainsKey("approved"), "an ordinary round stays as it was");
        }

        static void ApprovalWithoutTheNotesLeavesThemOnTheBoard()
        {
            var board = BoardWith(new RectangleF(1, 1, 5, 5));
            Round round;
            using (var bmp = new Bitmap(100, 100)) round = board.Seal(bmp, 1, "Preview", DateTime.UtcNow, true, false);
            Same(0, ((IList)round.Fields["notes"]).Count);
            board.Send(round);
            Same(1, board.Notes.Count);
        }

        static void ApprovalWithTheNotesTakesThemAlong()
        {
            var board = BoardWith(new RectangleF(1, 1, 5, 5));
            Round round;
            using (var bmp = new Bitmap(100, 100)) round = board.Seal(bmp, 1, "Preview", DateTime.UtcNow, true, true);
            Same(1, ((IList)round.Fields["notes"]).Count);
            board.Send(round);
            Same(0, board.Notes.Count);
        }

        static void SavedPageShowsTheApproval()
        {
            string page;
            using (var bmp = new Bitmap(100, 100)) page = Board.Page(BoardWith().Seal(bmp, 1, "Preview", DateTime.UtcNow, true, true));
            True(page.Contains("<p class=\"approved\">" + WebUtility.HtmlEncode(Say.Approval) + "</p>"), "the approval heads the page");
        }

        static void BarCountsTheNotes()
        {
            var board = BoardWith(new RectangleF(1, 1, 5, 5), new RectangleF(2, 2, 0, 0));
            Same(2, new Pinboard(board, 1).Bar.Count);
            Same(0, new Pinboard(new Board(), 1).Bar.Count);
        }

        static Stroke Line(float width, params float[] xy)
        {
            var points = new List<PointF>();
            for (int i = 0; i < xy.Length; i += 2) points.Add(new PointF(xy[i], xy[i + 1]));
            return new Stroke(width, points);
        }

        static Mark Drawing(params Stroke[] strokes) { return new Mark(new List<Stroke>(strokes)); }

        static void SPicksThePen()
        {
            var pinboard = new Pinboard(new Board(), 1);
            True(pinboard.Key(Keys.S), "S is taken");
            Same(Tool.Pen, pinboard.Bar.Tool);
            pinboard.Key(Keys.S);
            Same(Tool.None, pinboard.Bar.Tool);
        }

        static void PenWidthStaysBetweenOneAndTwentyFourPixels()
        {
            Same(1f, PenWidth.Fit(0));
            Same(24f, PenWidth.Fit(80));
            Same(7f, PenWidth.Fit(7.4f));
            Same(12f, PenWidth.Parse("12"));
            Same(PenWidth.Default, PenWidth.Parse(""));
            Same(PenWidth.Default, PenWidth.Parse("thick"));
            Same(PenWidth.Default, PenWidth.Parse("99"));
        }

        static void DrawingSpansItsStrokesAndHalfTheWidestLine()
        {
            var drawing = Drawing(Line(4, 10, 20, 50, 60), Line(10, 30, 40, 35, 45));
            Same(new RectangleF(5, 15, 50, 50), drawing.Box);
            True(drawing.Drawing && !drawing.Pin, "a drawing is neither a pin nor a box");
            True(!new Mark(new RectangleF(1, 1, 5, 5)).Drawing, "a box is no drawing");
        }

        static void EachSortOfMarkWearsItsOwnColour()
        {
            Same(Theme.Accent, Pins.Of(new Mark(new RectangleF(1, 1, 5, 5), SaveButton())));
            Same(Color.FromArgb(255, 131, 43), Pins.Of(new Mark(new RectangleF(1, 1, 0, 0))));
            Same(Color.FromArgb(165, 110, 255), Pins.Of(new Mark(new RectangleF(1, 1, 5, 5))));
            Same(Color.FromArgb(238, 83, 150), Pins.Of(Drawing(Line(4, 1, 1, 9, 9))));
        }

        static void NoteCardCountsTheStrokesOfADrawing()
        {
            Same(Say.DrawingSpot(2), Mark.Describe(new[] { Drawing(Line(4, 1, 1, 9, 9), Line(4, 2, 2, 8, 8)) }));
            Same(Say.DrawingSpot(1), Drawing(Line(4, 1, 1, 9, 9)).Own);
        }

        static void StrokeBackTakesTheLastStrokeOfTheDrawing()
        {
            var marks = new List<Mark> { new Mark(new RectangleF(1, 1, 0, 0)), Drawing(Line(4, 1, 1, 9, 9), Line(6, 2, 2, 8, 8)) };
            True(Note.StrokeBack(marks), "the second stroke goes");
            Same(1, marks[1].Strokes.Count);
            Same(4f, marks[1].Strokes[0].Width);
            True(Note.Inked(marks), "a drawing with a stroke left can be saved");
            True(Note.StrokeBack(marks), "the first one goes too");
            True(!Note.Inked(marks), "an empty drawing cannot be saved");
            True(!Note.StrokeBack(marks), "nothing is left to take back");
        }

        static void NoteWithoutADrawingHasNoStrokeToTakeBack()
        {
            var marks = new List<Mark>(Marks(new RectangleF(1, 1, 5, 5)));
            True(!Note.StrokeBack(marks), "no stroke to take back");
            True(Note.Inked(marks), "a note without a drawing is ready to save");
        }

        static void TakingBackAStrokeLeavesTheSavedNoteAlone()
        {
            var board = BoardWith();
            var note = board.Add(new[] { Drawing(Line(4, 1, 1, 9, 9), Line(6, 2, 2, 8, 8)) }, "Here", "");
            var editing = Note.Copy(note.Marks);
            Note.StrokeBack(editing);
            Same(2, note.Marks[0].Strokes.Count);
        }

        static void DrawingIsBackAfterARestartWithEveryStrokeAndWidth()
        {
            InFolder(folder =>
            {
                new Board(folder).Add(new[] { Drawing(Line(3, 10, 10, 20, 15, 30, 10), Line(12.5f, 5, 40, 60, 40)) }, "Circled", "Junker");
                var mark = new Board(folder).Notes[0].Marks[0];
                True(mark.Drawing, "the drawing comes back as a drawing");
                Same(2, mark.Strokes.Count);
                Same(3f, mark.Strokes[0].Width);
                Same(12.5f, mark.Strokes[1].Width);
                Same(3, mark.Strokes[0].Points.Count);
                Same(new PointF(20, 15), mark.Strokes[0].Points[1]);
            });
        }

        static void NotesAreStoredWithoutAKind()
        {
            InFolder(folder =>
            {
                new Board(folder).Add(Marks(new RectangleF(1, 2, 3, 4)), "plain", "");
                True(!File.ReadAllText(Path.Combine(folder, "notes.json")).Contains("kind"), "no kind on disk");
            });
        }

        static void NotesKeptWithAKindStillComeBack()
        {
            InFolder(folder =>
            {
                Directory.CreateDirectory(folder);
                File.WriteAllText(Path.Combine(folder, "notes.json"),
                    "{\"notes\":[{\"number\":4,\"kind\":\"bug\",\"text\":\"old\",\"author\":\"\",\"marks\":[{\"x\":1,\"y\":2,\"width\":3,\"height\":4}]}]}");
                var board = new Board(folder);
                Same(1, board.Notes.Count);
                Same("old", board.Notes[0].Text);
                Same(5, board.Next);
            });
        }

        static void RoundCarriesEveryStrokeOfADrawingInPictureCoordinates()
        {
            var board = BoardWith();
            board.Add(new[] { Drawing(Line(4, 100, 50, 140, 80), Line(8, 120, 60, 130, 70)) }, "Round this", "Junker");
            var note = Field(RoundOf(board, new Size(1200, 900), 1.5f), 0);
            var mark = MarkOf(note, 0);
            Same(true, mark["drawing"]);
            Same(144, mark["x"]);
            Same(69, mark["y"]);
            Same(72, mark["width"]);
            Same(57, mark["height"]);
            var strokes = (IList)mark["strokes"];
            Same(2, strokes.Count);
            var first = (Dictionary<string, object>)strokes[0];
            Same(6.0, first["width"]);
            var points = (IList)first["points"];
            Same(2, points.Count);
            Same(150, ((IList)points[0])[0]);
            Same(75, ((IList)points[0])[1]);
            Same(210, ((IList)points[1])[0]);
            Same(12.0, ((Dictionary<string, object>)strokes[1])["width"]);
            True(!note.ContainsKey("kind"), "a note has no kind");
        }

        static Bitmap Filled(Color color)
        {
            var bmp = new Bitmap(200, 100);
            using (var g = Graphics.FromImage(bmp)) g.Clear(color);
            return bmp;
        }

        // A corner of a picture, which no mark at 20, 20 reaches.
        static int Corner(object png)
        {
            using (var ms = new MemoryStream(Convert.FromBase64String((string)png)))
            using (var bmp = new Bitmap(ms))
                return bmp.GetPixel(1, 1).ToArgb();
        }

        static void NotesPinnedOnDifferentScreensKeepTheirOwnPictures()
        {
            var board = BoardWith();
            using (var welcome = Filled(Color.Red))
            using (var settings = Filled(Color.Blue))
            using (var sent = Filled(Color.Green))
            {
                board.Add(Marks(new RectangleF(20, 20, 40, 40)), "On the welcome dialog", "", welcome);
                board.Add(Marks(new RectangleF(20, 20, 40, 40)), "In the settings", "", settings);
                var round = board.Seal(sent, 1, "t", DateTime.UtcNow).Fields;
                Same(Color.Red.ToArgb(), Corner(MarkOf(Field(round, 0), 0)["image"]));
                Same(Color.Blue.ToArgb(), Corner(MarkOf(Field(round, 1), 0)["image"]));
                var pictures = (IList)round["pictures"];
                Same(2, pictures.Count);
                Same(Color.Red.ToArgb(), Corner(((Dictionary<string, object>)pictures[0])["image"]));
                Same(Color.Blue.ToArgb(), Corner(((Dictionary<string, object>)pictures[1])["image"]));
                Same(1, Field(round, 0)["picture"]);
                Same(2, Field(round, 1)["picture"]);
                Same(Color.Red.ToArgb(), Corner(round["image"]));
            }
        }

        static void NotesPinnedOnTheSameScreenShareOnePicture()
        {
            var board = BoardWith();
            using (var first = Filled(Color.Red))
            using (var again = Filled(Color.Red))
            using (var sent = Filled(Color.Green))
            {
                board.Add(Marks(new RectangleF(20, 20, 40, 40)), "One", "", first);
                board.Add(Marks(new RectangleF(80, 20, 40, 40)), "Two", "", again);
                var round = board.Seal(sent, 1, "t", DateTime.UtcNow).Fields;
                True(!round.ContainsKey("pictures"), "one picture needs no list");
                True(!Field(round, 0).ContainsKey("picture"), "nor a number on the note");
                Same(Color.Red.ToArgb(), Corner(round["image"]));
            }
        }

        static void NoteWithoutAPictureOfItsOwnUsesTheOneTakenWhenSent()
        {
            var board = BoardWith(new RectangleF(20, 20, 40, 40));
            using (var sent = Filled(Color.Green))
            {
                var round = board.Seal(sent, 1, "t", DateTime.UtcNow).Fields;
                Same(Color.Green.ToArgb(), Corner(MarkOf(Field(round, 0), 0)["image"]));
                Same(Color.Green.ToArgb(), Corner(round["image"]));
            }
        }

        static void SavedPageShowsEveryPictureWithItsNotes()
        {
            var board = BoardWith();
            string page;
            using (var welcome = Filled(Color.Red))
            using (var settings = Filled(Color.Blue))
            using (var sent = Filled(Color.Green))
            {
                board.Add(Marks(new RectangleF(20, 20, 40, 40)), "One", "", welcome);
                board.Add(Marks(new RectangleF(20, 20, 40, 40)), "Two", "", settings);
                board.Add(Marks(new RectangleF(80, 20, 40, 40)), "Three", "", settings);
                page = Board.Page(board.Seal(sent, 1, "t", DateTime.UtcNow));
            }
            True(page.Contains(Say.PictureOf(1, new List<int> { 1 })), page);
            True(page.Contains(Say.PictureOf(2, new List<int> { 2, 3 })), page);
        }

        static void PictureNamesTheNotesOnIt()
        {
            bool german = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "de";
            Same(german ? "Bild 1: Notiz 4" : "Picture 1: note 4", Say.PictureOf(1, new List<int> { 4 }));
            Same(german ? "Bild 2: Notizen 2, 3" : "Picture 2: notes 2, 3", Say.PictureOf(2, new List<int> { 2, 3 }));
        }

        static void NotePictureIsBackAfterARestart()
        {
            InFolder(folder =>
            {
                using (var welcome = Filled(Color.Red)) new Board(folder).Add(Marks(new RectangleF(20, 20, 40, 40)), "Here", "", welcome);
                var note = new Board(folder).Notes[0];
                True(note.Shot != null, "the picture comes back");
                Same(Color.Red.ToArgb(), note.Shot.GetPixel(1, 1).ToArgb());
            });
        }

        static void DrawingSurvivesTheJsonSerializer()
        {
            var board = BoardWith();
            board.Add(new[] { Drawing(Line(5, 10, 10, 30, 30)) }, "Here", "");
            var json = new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.Serialize(RoundOf(board, new Size(100, 100), 1));
            True(json.Contains("\"strokes\":[{\"width\":5,\"points\":[[10,10],[30,30]]}]"), json.Substring(Math.Max(0, json.IndexOf("\"strokes\""))));
        }

        static void SavedPageNamesTheWidthOfEveryStrokeAndNoKind()
        {
            var board = BoardWith();
            board.Add(new[] { Drawing(Line(4, 10, 10, 30, 30), Line(12, 20, 10, 20, 40)) }, "Here", "");
            string page;
            using (var bmp = new Bitmap(100, 100)) page = Board.Page(board.Seal(bmp, 1, "t", DateTime.UtcNow));
            True(page.Contains(WebUtility.HtmlEncode(Say.Strokes(new[] { 4.0, 12.0 }))), "the widths are on the page");
            True(!page.Contains("class=\"kind\""), "no kind badge");
        }

        static void PenAndNoteGlyphsLeaveInk()
        {
            foreach (var glyph in new[] { Glyph.Pen, Glyph.Mark })
                using (var bmp = new Bitmap(28, 28))
                {
                    using (var g = Graphics.FromImage(bmp)) Glyphs.Draw(g, glyph, new RectangleF(0, 0, 28, 28), Color.Black, 1);
                    int inked = 0;
                    for (int x = 0; x < 28; x++)
                        for (int y = 0; y < 28; y++)
                            if (bmp.GetPixel(x, y).A > 128) inked++;
                    True(inked > 150, glyph + " is filled, " + inked + " pixels");
                }
        }

        static Element Found(string role, string name, int x, int y, int width, int height)
        {
            return new Element { Role = role, Name = name, Box = new Rectangle(x, y, width, height) };
        }

        static string RefusalOf(Action act)
        {
            try { act(); }
            catch (Refused e) { return e.Message; }
            throw new Exception("was not refused");
        }

        static void ControlTypesMapOntoTheClosedSetOfRoles()
        {
            Same("button", ControlTree.Role(ControlType.Button));
            Same("button", ControlTree.Role(ControlType.SplitButton));
            Same("link", ControlTree.Role(ControlType.Hyperlink));
            Same("edit", ControlTree.Role(ControlType.Edit));
            Same("checkbox", ControlTree.Role(ControlType.CheckBox));
            Same("radio", ControlTree.Role(ControlType.RadioButton));
            Same("combobox", ControlTree.Role(ControlType.ComboBox));
            Same("menuitem", ControlTree.Role(ControlType.MenuItem));
            Same("tab", ControlTree.Role(ControlType.TabItem));
            Same("listitem", ControlTree.Role(ControlType.ListItem));
            Same("treeitem", ControlTree.Role(ControlType.TreeItem));
            Same("slider", ControlTree.Role(ControlType.Slider));
            Same("text", ControlTree.Role(ControlType.Text));
        }

        static void ContainersAndPicturesHaveNoRole()
        {
            foreach (var type in new[] { ControlType.Pane, ControlType.Group, ControlType.Document, ControlType.Window, ControlType.Image, null })
                Same(null, ControlTree.Role(type));
        }

        static void HiddenEmptyAndDisabledNamelessControlsAreLeftOut()
        {
            var box = new Rectangle(10, 10, 50, 20);
            True(ControlTree.Pick(ControlType.Button, "Save", box, true, true, false) == null, "offscreen");
            True(ControlTree.Pick(ControlType.Button, "Save", new Rectangle(10, 10, 0, 20), false, true, false) == null, "zero width");
            True(ControlTree.Pick(ControlType.Button, "", box, false, false, false) == null, "disabled without a name");
            True(ControlTree.Pick(ControlType.Text, " ", box, false, true, false) == null, "text without a name");
            True(ControlTree.Pick(ControlType.Pane, "Main", box, false, true, false) == null, "a pane");
            Same("Save", ControlTree.Pick(ControlType.Button, "Save", box, false, false, false).Name);
            Same("", ControlTree.Pick(ControlType.Button, null, box, false, true, false).Name);
        }

        static void NamesAreTrimmedToOneShortLine()
        {
            var box = new Rectangle(0, 0, 5, 5);
            Same("Save as file", ControlTree.Pick(ControlType.Button, "  Save as\r\n  file ", box, false, true, false).Name);
            Same(80, ControlTree.Pick(ControlType.Text, new string('x', 200), box, false, true, false).Name.Length);
        }

        static void PasswordFieldShowsOnlyItsRole()
        {
            var field = ControlTree.Pick(ControlType.Edit, "hunter2", new Rectangle(0, 0, 100, 20), false, true, true);
            Same("edit", field.Role);
            Same("", field.Name);
        }

        static void ControlsComeInReadingOrderInPictureCoordinates()
        {
            var found = new List<Element>
            {
                Found("button", "OK", 500, 700, 100, 40),
                Found("edit", "Search", 120, 220, 400, 30),
                Found("text", "Status", 50, 760, 200, 20),
                Found("link", "Away", 1000, 220, 50, 20),
                Found("checkbox", "Wrap", 110, 220, 10, 10),
            };
            var listed = ControlTree.Arrange(found, new Rectangle(100, 200, 800, 600), 0.5);
            Same(4, listed.Count);
            Same("e1 Wrap {X=5,Y=10,Width=5,Height=5}", listed[0].Ref + " " + listed[0].Name + " " + listed[0].Box);
            Same("e2 Search {X=10,Y=10,Width=200,Height=15}", listed[1].Ref + " " + listed[1].Name + " " + listed[1].Box);
            Same("e3 OK {X=200,Y=250,Width=50,Height=20}", listed[2].Ref + " " + listed[2].Name + " " + listed[2].Box);
            Same("e4 Status {X=0,Y=280,Width=75,Height=10}", listed[3].Ref + " " + listed[3].Name + " " + listed[3].Box);
        }

        static void LookListsAtMostAHundredAndFiftyControls()
        {
            var found = new List<Element>();
            for (int i = 0; i < 200; i++) found.Add(Found("listitem", "Row " + i, 0, i * 10, 100, 10));
            var listed = ControlTree.Arrange(found, new Rectangle(0, 0, 100, 2000), 1);
            Same(150, listed.Count);
            Same("e150", listed[149].Ref);
            Same("Row 149", listed[149].Name);
        }

        static void ControlsSurviveTheJsonSerializer()
        {
            var listed = ControlTree.Arrange(new List<Element> { Found("button", "Add", 430, 40, 60, 30) }, new Rectangle(0, 0, 600, 400), 1);
            var json = new JavaScriptSerializer().Serialize(listed.ConvertAll(e => e.Fields()));
            Same("[{\"ref\":\"e1\",\"role\":\"button\",\"name\":\"Add\",\"x\":430,\"y\":40,\"width\":60,\"height\":30}]", json);
        }

        static void RefStandsForTheCentreOfItsControl()
        {
            var last = ControlTree.Arrange(new List<Element> { Found("button", "Add", 430, 40, 60, 31) }, new Rectangle(0, 0, 600, 400), 1);
            var args = new Dictionary<string, object> { { "cmd", "click" }, { "ref", "e1" } };
            Panel.Aim(args, last, "Click");
            Same(460.0, args["x"]);
            Same(55.5, args["y"]);
        }

        static void UnknownRefIsRefused()
        {
            var last = ControlTree.Arrange(new List<Element> { Found("button", "Add", 0, 0, 10, 10) }, new Rectangle(0, 0, 600, 400), 1);
            var args = new Dictionary<string, object> { { "ref", "e12" } };
            Same("There is no element e12 from the last look. Take a new look.", RefusalOf(() => Panel.Aim(args, last, "Click")));
            True(!args.ContainsKey("x"), "no point was made up");
        }

        static void RefBeforeAnyLookIsRefused()
        {
            var args = new Dictionary<string, object> { { "ref", "e1" } };
            Same("There is no element e1 from the last look. Take a new look.", RefusalOf(() => Panel.Aim(args, null, "Scroll")));
        }

        static void PointWithoutRefPassesAsItIs()
        {
            var args = new Dictionary<string, object> { { "x", 12 }, { "y", 34 } };
            Panel.Aim(args, null, "Click");
            Same(12, args["x"]);
            Same(34, args["y"]);
        }

        static void ClickOrScrollWithoutPointOrRefIsRefused()
        {
            var click = new Dictionary<string, object>();
            var scroll = new Dictionary<string, object> { { "x", 5 }, { "amount", 3 } };
            Same("Click needs x and y or a ref from look.", RefusalOf(() => Panel.Aim(click, null, "Click")));
            Same("Scroll needs x and y or a ref from look.", RefusalOf(() => Panel.Aim(scroll, null, "Scroll")));
        }

        static void ShareKnowsItsWindowByProcessAndStart()
        {
            var share = new Share { Pid = 42, Started = 131000000000000000 };
            True(share.Owns(42, 131000000000000000), "same process, same start");
            True(!share.Owns(42, 131000000000000001), "a new process under the old id");
            True(!share.Owns(43, 131000000000000000), "another process");
        }

        static void ChosenWindowRemembersItsProcess()
        {
            using (var form = new Form())
            {
                var share = Share.Of(form.Handle);
                using (var me = Process.GetCurrentProcess())
                {
                    Same((uint)me.Id, share.Pid);
                    Same(me.StartTime.ToFileTimeUtc(), share.Started);
                }
                True(!share.Gone, "the window is still there");
                form.Dispose();
                True(share.Gone, "the window has closed");
            }
        }

        // Browsers such as Firefox run all their windows on one thread, and that thread has one focus.
        static void KeysIgnoreAFocusInAnotherWindowOfTheSameThread()
        {
            using (var shared = new Form { StartPosition = FormStartPosition.Manual, Location = new Point(40, 40), Size = new Size(300, 200) })
            using (var other = new Form { StartPosition = FormStartPosition.Manual, Location = new Point(380, 40), Size = new Size(300, 200) })
            {
                var sharedBox = new TextBox();
                var otherBox = new TextBox();
                shared.Controls.Add(sharedBox);
                other.Controls.Add(otherBox);
                shared.Show();
                other.Show();
                other.Activate();
                otherBox.Focus();
                Application.DoEvents();
                Same(otherBox.Handle, Win.KeyTarget(other.Handle));
                Same(IntPtr.Zero, Win.KeyTarget(shared.Handle));
            }
        }

        // A form kept off the taskbar gets a hidden owner window from WinForms, and that owner
        // may lie between the share and the marks above it.
        static void MarksRightAboveTheShareStayPutOverTheirHiddenOwners()
        {
            using (var share = new Form { ShowInTaskbar = true, StartPosition = FormStartPosition.Manual, Location = new Point(40, 40), Size = new Size(300, 200) })
            using (var mark = new Form { ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Location = new Point(60, 60), Size = new Size(100, 80) })
            {
                share.Show();
                mark.Show();
                var owner = Native.GetWindow(mark.Handle, 4);
                True(owner != IntPtr.Zero && !Native.IsWindowVisible(owner), "the mark has a hidden owner");
                Native.SetWindowPos(mark.Handle, IntPtr.Zero, 0, 0, 0, 0, Win.KeepPlace);
                Native.SetWindowPos(owner, mark.Handle, 0, 0, 0, 0, Win.KeepPlace);
                Native.SetWindowPos(share.Handle, owner, 0, 0, 0, 0, Win.KeepPlace);
                Same(owner, Win.Above(share.Handle));
                IntPtr next;
                True(Panel.Settled(share.Handle, new List<IntPtr> { mark.Handle }, out next), "the mark lies right above the share");
            }
        }

        static void SecondStartFindsThePanelByItsTitle()
        {
            using (var form = new Form { Text = "KnightSight" })
            {
                var panel = form.Handle;
                Same(panel, Win.Running(0));
                form.Text = "KnightSight notes";
                True(Win.Running(0) != panel, "another title is not the panel");
            }
        }

        static void SecondStartSkipsItsOwnWindows()
        {
            using (var form = new Form { Text = "KnightSight" })
            {
                var panel = form.Handle;
                True(Win.Running((uint)Process.GetCurrentProcess().Id) != panel, "its own window is not the running panel");
            }
        }

        static void ScreenTitleNamesItsNumberAndSize()
        {
            bool german = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "de";
            Same(german ? "Bildschirm 2 (2560 x 1440)" : "Screen 2 (2560 x 1440)", Say.ScreenTitle(2, new Size(2560, 1440)));
        }

        static void ScreenUnderThePointerIsTheOneChosen()
        {
            var screens = new[] { new Rectangle(0, 0, 1920, 1080), new Rectangle(-2560, -200, 2560, 1440) };
            Same(0, ScreenPicker.Under(screens, new Point(1919, 1079)));
            Same(1, ScreenPicker.Under(screens, new Point(-1, 0)));
            Same(-1, ScreenPicker.Under(screens, new Point(1920, 500)));
        }

        static void PointOnThePanelIsRefused()
        {
            var own = new[] { new Rectangle(660, 418, 600, 244), new Rectangle(1300, 100, 320, 480) };
            Same("That point lies on KnightSight itself.", RefusalOf(() => Panel.Clear(new Point(660, 418), own)));
            Same("That point lies on KnightSight itself.", RefusalOf(() => Panel.Clear(new Point(1400, 300), own)));
        }

        static void PointBesideThePanelPasses()
        {
            var own = new[] { new Rectangle(660, 418, 600, 244) };
            Panel.Clear(new Point(1260, 500), own);
            Panel.Clear(new Point(700, 417), own);
            Panel.Clear(new Point(700, 500), new Rectangle[0]);
        }

        static void InputThatWentOutCountsAsSent()
        {
            using (var form = new Form())
            {
                Input.Sent = false;
                Input.PostText(form.Handle, "a");
                True(Input.Sent, "a posted character counts");
            }
        }

        static void KeysGoToTheDialogAWindowWaitsOn()
        {
            using (var owner = new Form())
            using (var dialog = new Form())
            {
                Shown(owner, dialog);
                owner.Enabled = false;
                Same(dialog.Handle, Win.ModalDialog(owner.Handle));
            }
        }

        static void KeysStayWithAWindowThatWaitsOnNoDialog()
        {
            using (var owner = new Form())
            using (var palette = new Form())
            {
                Shown(owner, palette);
                Same(IntPtr.Zero, Win.ModalDialog(owner.Handle));
            }
        }

        [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hWnd, int cmd);

        // Form.Show refuses to run without an interactive desktop, so the windows come up natively.
        static void Shown(Form owner, Form popup)
        {
            popup.Owner = owner;
            ShowWindow(owner.Handle, 4);
            ShowWindow(popup.Handle, 4);
        }

        static void InputThatNeverLeftCountsAsUnsent()
        {
            var form = new Form();
            var gone = form.Handle;
            form.Dispose();
            Input.Sent = false;
            RefusalOf(() => Input.PostText(gone, "a"));
            True(!Input.Sent, "nothing was posted");
        }
    }
}
