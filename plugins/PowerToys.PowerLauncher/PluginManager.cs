// Part of ToysRust. MIT license.
using System.Collections.Generic;
using System.Linq;

using Wox.Plugin;

namespace PowerLauncher.Plugin
{
    /// <summary>The part of PowerToys' own that plugins look at.</summary>
    public static class PluginManager
    {
        public static List<PluginPair> AllPlugins { get; } = [];

        public static List<PluginPair> GlobalPlugins => AllPlugins.Where(p => p.Metadata.IsGlobal).ToList();

        public static IEnumerable<PluginPair> NonGlobalPlugins => AllPlugins.Where(p => !string.IsNullOrWhiteSpace(p.Metadata.ActionKeyword));

        public static IPublicAPI API { get; set; }

        public static PluginPair GetPluginForId(string id) => AllPlugins.FirstOrDefault(p => p.Metadata.ID == id);
    }
}
