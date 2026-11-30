use gpui_kit::actions;

actions!(
    mars,
    [
        Quit,
        About,
        HideMars,
        HideOthers,
        ShowAll,
        CloseWindow,
        Minimize,
        Zoom,
        NewRequest,
        NewCollection,
        ImportFile,
        ExportWorkspace,
        EditEnvironments,
        SendRequest,
        UseGalaxyTheme,
        UseGraphiteTheme,
        SearchRequests,
        ToggleDevTools,
        CloseTab,
        NextTab,
        PreviousTab
    ]
);
