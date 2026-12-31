// Part of ToysRust. MIT license.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media.Imaging;

using Common.UI;
using ManagedCommon;
using Microsoft.PowerToys.Settings.UI.Library;
using PowerLauncher.Plugin;
using Wox.Infrastructure;
using Wox.Infrastructure.Storage;
using Wox.Plugin;
using Wox.Plugin.Logger;

namespace ToysRust.Plugins;

/// <summary>One plugin: a question at a time, and of those that wait only the newest.</summary>
internal sealed class Slot(PluginPair pair)
{
    public readonly PluginPair Pair = pair;
    public readonly Lock Lock = new();

    /// <summary>The newest question waiting, one for the quick answer and one for the slow one.</summary>
    public readonly JsonNode[] Waiting = new JsonNode[2];
    public bool Busy;

    /// <summary>What was answered last, to run what the user chooses.</summary>
    public readonly (int Question, List<(Result Result, List<ContextMenuResult> Menu)> Items)[] Answers = [(-1, []), (-1, [])];
}

/// <summary>Runs the community plugins of PowerToys Run for ToysRust: a line of JSON for each question and answer.</summary>
internal sealed partial class Program : IPublicAPI
{
    private const int Most = 100;
    private static readonly Lock Writing = new();
    private static readonly Dictionary<string, Slot> Slots = new(StringComparer.OrdinalIgnoreCase);
    private static StreamWriter _out;
    private Theme _theme = Theme.Dark;

    public event ThemeChangedHandler ThemeChanged;

    [LibraryImport("kernel32.dll")]
    private static partial IntPtr GetStdHandle(int which);

    [LibraryImport("kernel32.dll")]
    private static partial int SetStdHandle(int which, IntPtr handle);

    [LibraryImport("kernel32.dll")]
    private static partial int SetHandleInformation(IntPtr handle, int mask, int flags);

    [STAThread]
    private static void Main()
    {
        // What a plugin, or a program it starts, prints must not end up among the answers.
        _out = new StreamWriter(Console.OpenStandardOutput()) { AutoFlush = true };
        foreach (var which in new[] { -10, -11 })
        {
            _ = SetHandleInformation(GetStdHandle(which), 1, 0);
        }

        var input = new StreamReader(Console.OpenStandardInput());
        Console.SetOut(TextWriter.Null);
        _ = SetStdHandle(-10, 0);
        _ = SetStdHandle(-11, 0);

        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        app.DispatcherUnhandledException += (_, e) =>
        {
            Log.Exception("A plugin failed", e.Exception, typeof(Program));
            e.Handled = true;
        };
        TaskScheduler.UnobservedTaskException += (_, e) => e.SetObserved();
        StringMatcher.Instance = new StringMatcher();
        var api = new Program();
        PluginManager.API = api;
        new Thread(() =>
        {
            while (input.ReadLine() is { } line)
            {
                try
                {
                    api.Obey(JsonNode.Parse(line), app);
                }
                catch (Exception e)
                {
                    Log.Exception("Not understood", e, typeof(Program));
                }
            }

            // ToysRust has closed, or wants us to.
            foreach (var slot in Slots.Values)
            {
                Try(slot, "close", () => (slot.Pair.Plugin as ISavable)?.Save());
                Try(slot, "close", () => (slot.Pair.Plugin as IDisposable)?.Dispose());
            }

            Environment.Exit(0);
        }) { IsBackground = true }.Start();
        app.Run();
    }

    private static void Say(object what)
    {
        var line = JsonSerializer.Serialize(what);
        lock (Writing)
        {
            _out.WriteLine(line);
        }
    }

    private static string Try(Slot slot, string what, Action run)
    {
        try
        {
            run();
            return null;
        }
        catch (Exception e)
        {
            Log.Exception($"{slot.Pair.Metadata.Name}: {what}", e, typeof(Program));
            return e.Message;
        }
    }

    private void Obey(JsonNode j, Application app)
    {
        var slot = (string)j["id"] is { } id ? Slots.GetValueOrDefault(id) : null;
        switch ((string)j["do"])
        {
            case "open":
                _theme = (bool)j["dark"] ? Theme.Dark : Theme.Light;
                Open(j["plugins"].AsArray(), app);
                break;
            case "theme":
                var old = _theme;
                _theme = (bool)j["dark"] ? Theme.Dark : Theme.Light;
                if (old != _theme)
                {
                    app.Dispatcher.Invoke(() => ThemeChanged?.Invoke(old, _theme));
                }

                break;
            case "settings" when slot != null:
                Settings(slot, j["entry"]);
                break;
            case "ask" when slot != null:
                lock (slot.Lock)
                {
                    slot.Waiting[(bool)j["slow"] ? 1 : 0] = j;
                    if (!slot.Busy)
                    {
                        slot.Busy = true;
                        Task.Run(() => Work(slot));
                    }
                }

                break;
            case "act" when slot != null:
                app.Dispatcher.BeginInvoke(() => Act(slot, j));
                break;
        }
    }

    private void Open(JsonArray plugins, Application app)
    {
        var all = new List<(Slot Slot, JsonNode Entry)>();
        foreach (var p in plugins)
        {
            var dir = (string)p["dir"];
            var id = (string)p["id"];
            try
            {
                var meta = JsonSerializer.Deserialize<PluginMetadata>(File.ReadAllText(Path.Combine(dir, "plugin.json")));
                meta.PluginDirectory = dir;
                meta.Disabled = false;
                var slot = new Slot(app.Dispatcher.Invoke(() => new PluginPair(meta)));
                if (slot.Pair.Plugin == null)
                {
                    Say(new { opened = id, ok = false });
                    continue;
                }

                PluginManager.AllPlugins.Add(slot.Pair);
                Slots[id] = slot;
                all.Add((slot, p["entry"]));
            }
            catch (Exception e)
            {
                Log.Exception($"Can't load {dir}", e, typeof(Program));
                Say(new { opened = id, ok = false });
            }
        }

        Parallel.ForEach(all, p =>
        {
            var pair = p.Slot.Pair;
            Try(p.Slot, "start", () => pair.InitializePlugin(this));
            var options = Settings(p.Slot, p.Entry);
            Say(new { opened = pair.Metadata.ID, ok = pair.IsPluginInitialized, slow = pair.Plugin is IDelayedExecutionPlugin, options });
        });
    }

    /// <summary>Gives a plugin its settings. Returns its options with the values the user chose.</summary>
    private static List<PluginAdditionalOption> Settings(Slot slot, JsonNode entry)
    {
        var meta = slot.Pair.Metadata;
        var saved = entry?.Deserialize<PowerLauncherPluginSettings>() ?? new PowerLauncherPluginSettings { ActionKeyword = meta.ActionKeyword, IsGlobal = meta.IsGlobal };
        meta.ActionKeyword = saved.ActionKeyword;
        meta.IsGlobal = saved.IsGlobal;
        var options = new List<PluginAdditionalOption>();
        if (slot.Pair.Plugin is not ISettingProvider provider)
        {
            return options;
        }

        Try(slot, "options", () => options = provider.AdditionalOptions?.ToList() ?? []);
        foreach (var option in options)
        {
            if (saved.AdditionalOptions?.FirstOrDefault(o => o.Key == option.Key) is { } chosen)
            {
                (option.Value, option.ComboBoxValue, option.TextValue, option.NumberValue) = (chosen.Value, chosen.ComboBoxValue, chosen.TextValue, chosen.NumberValue);
            }
        }

        saved.Id = meta.ID;
        saved.Name = meta.Name;
        saved.AdditionalOptions = options;
        Try(slot, "settings", () => provider.UpdateSettings(saved));
        Try(slot, "settings", () => (slot.Pair.Plugin as IReloadable)?.ReloadData());
        return options;
    }

    private static void Work(Slot slot)
    {
        while (true)
        {
            JsonNode j;
            bool slow;
            lock (slot.Lock)
            {
                slow = slot.Waiting[0] == null;
                j = slot.Waiting[slow ? 1 : 0];
                slot.Waiting[slow ? 1 : 0] = null;
                if (j == null)
                {
                    slot.Busy = false;
                    return;
                }
            }

            var pair = slot.Pair;
            var n = (int)j["n"];
            List<Result> found = null;
            if (pair.IsPluginInitialized)
            {
                var query = new Query((string)j["text"], (string)j["keyword"]);
                Try(slot, "query", () => found = slow ? (pair.Plugin as IDelayedExecutionPlugin)?.Query(query, true) : pair.Plugin.Query(query));
            }

            var items = new List<(Result, List<ContextMenuResult>)>();
            foreach (var r in (found ?? []).Where(r => r?.Title != null).OrderByDescending(r => r.Score).Take(Most))
            {
                List<ContextMenuResult> menu = null;
                Try(slot, "buttons", () =>
                {
                    r.PluginDirectory = pair.Metadata.PluginDirectory;
                    r.PluginID = pair.Metadata.ID;
                    r.Metadata = pair.Metadata;
                    menu = (pair.Plugin as IContextMenu)?.LoadContextMenus(r);
                });
                items.Add((r, menu ?? []));
            }

            // A list of its own: what is read here is what the user will see.
            lock (slot.Lock)
            {
                slot.Answers[slow ? 1 : 0] = (n, items);
            }

            Say(new { n, id = pair.Metadata.ID, slow, items = items.Select(i => Show(slot, i.Item1, i.Item2)).ToList() });
        }
    }

    private static object Show(Slot slot, Result r, List<ContextMenuResult> menu) => new
    {
        title = r.Title,
        sub = r.SubTitle ?? string.Empty,
        icon = string.IsNullOrEmpty(r.IcoPath) ? null : r.IcoPath,
        png = string.IsNullOrEmpty(r.IcoPath) && r.Icon != null ? Drawn(slot, r) : null,
        score = r.Score,
        @fixed = r.DisableUsageBasedScoring,
        text = r.QueryTextDisplay ?? string.Empty,
        marks = r.TitleHighlightData ?? [],
        menu = menu.Select(m => new
        {
            title = m.Title ?? string.Empty,
            glyph = m.Glyph ?? string.Empty,
            key = KeyInterop.VirtualKeyFromKey(m.AcceleratorKey),
            ctrl = m.AcceleratorModifiers.HasFlag(ModifierKeys.Control),
            shift = m.AcceleratorModifiers.HasFlag(ModifierKeys.Shift),
            other = (m.AcceleratorModifiers & (ModifierKeys.Alt | ModifierKeys.Windows)) != 0,
        }),
    };

    /// <summary>The picture a result draws itself, as a PNG.</summary>
    private static string Drawn(Slot slot, Result r)
    {
        string png = null;
        Try(slot, "icon", () => Application.Current.Dispatcher.Invoke(() =>
        {
            if (r.Icon() is BitmapSource picture)
            {
                var encoder = new PngBitmapEncoder();
                encoder.Frames.Add(BitmapFrame.Create(picture));
                using var data = new MemoryStream();
                encoder.Save(data);
                png = Convert.ToBase64String(data.ToArray());
            }
        }));
        return png;
    }

    private static void Act(Slot slot, JsonNode j)
    {
        Func<ActionContext, bool> action = null;
        lock (slot.Lock)
        {
            var (question, items) = slot.Answers[(bool)j["slow"] ? 1 : 0];
            var (at, button) = ((int)j["at"], (int)j["button"]);
            if (question == (int)j["n"] && at < items.Count)
            {
                action = button < 0 ? items[at].Result.Action : items[at].Menu.ElementAtOrDefault(button)?.Action;
            }
        }

        var hide = false;
        Try(slot, "action", () => hide = action?.Invoke(new ActionContext
        {
            SpecialKeyState = new SpecialKeyState { CtrlPressed = (bool)j["ctrl"], ShiftPressed = (bool)j["shift"], AltPressed = (bool)j["alt"] },
        }) ?? false);
        Say(new { acted = true, hide });
    }

    public void ChangeQuery(string query, bool requery = false) => Say(new { query, requery });

    public void RemoveUserSelectedItem(Result result)
    {
    }

    public Theme GetCurrentTheme() => _theme;

    public void SaveAppAllSettings()
    {
        foreach (var slot in Slots.Values)
        {
            Try(slot, "save", () => (slot.Pair.Plugin as ISavable)?.Save());
        }
    }

    public void ReloadAllPluginData()
    {
        foreach (var slot in Slots.Values)
        {
            Try(slot, "reload", () => (slot.Pair.Plugin as IReloadable)?.ReloadData());
        }
    }

    public void CheckForNewUpdate()
    {
    }

    public void ShowMsg(string title, string subTitle = "", string iconPath = "", bool useMainWindowAsOwner = true) =>
        Application.Current.Dispatcher.Invoke(() => MessageBox.Show(subTitle, title));

    public List<PluginPair> GetAllPlugins() => PluginManager.AllPlugins.ToList();

    public void ShowNotification(string text, string secondaryText = null) => Say(new { notify = text, more = secondaryText ?? string.Empty });
}
