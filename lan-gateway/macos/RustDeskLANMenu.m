#import <AppKit/AppKit.h>
#import <signal.h>
#import <stdbool.h>

extern void rustdesk_lan_request_permissions(void);
extern bool rustdesk_lan_screen_recording_allowed(void);
extern bool rustdesk_lan_accessibility_allowed(void);

@interface RustDeskLANMenuDelegate : NSObject <NSApplicationDelegate>
@property(nonatomic, strong) NSURL *appDirectory;
@property(nonatomic, strong) NSURL *supportDirectory;
@property(nonatomic, copy) NSString *bindAddress;
@property(nonatomic, strong) NSStatusItem *statusItem;
@property(nonatomic, strong) NSMenuItem *statusMenuItem;
@property(nonatomic, strong) NSMenuItem *permissionMenuItem;
@property(nonatomic, strong) NSMenuItem *startMenuItem;
@property(nonatomic, strong) NSMenuItem *stopMenuItem;
@property(nonatomic, strong) NSTimer *refreshTimer;
@property(nonatomic) BOOL terminating;
@end

@implementation RustDeskLANMenuDelegate

- (instancetype)init {
    self = [super init];
    if (self) {
        NSURL *home = [NSURL fileURLWithPath:NSHomeDirectory() isDirectory:YES];
        _appDirectory = [home URLByAppendingPathComponent:@"Applications/RustDesk LAN.app"
                                              isDirectory:YES];
        _supportDirectory = [home
            URLByAppendingPathComponent:@"Library/Application Support/RustDesk LAN"
                             isDirectory:YES];
        _bindAddress = NSProcessInfo.processInfo.environment[@"RUSTDESK_LAN_BIND"]
            ?: @"192.168.1.224:6080";
    }
    return self;
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    (void)notification;
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    [self configureStatusItem];
    [self refreshStatus];
    [self runControl:@"start-macos.sh"];
    self.refreshTimer = [NSTimer scheduledTimerWithTimeInterval:1.0
                                                         target:self
                                                       selector:@selector(refreshStatus)
                                                       userInfo:nil
                                                        repeats:YES];
}

- (void)applicationWillTerminate:(NSNotification *)notification {
    (void)notification;
    [self.refreshTimer invalidate];
    if (!self.terminating) {
        [self runControl:@"stop-macos.sh"];
    }
}

- (void)configureStatusItem {
    self.statusItem =
        [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    self.statusItem.button.toolTip = @"RustDesk LAN";

    NSMenu *menu = [[NSMenu alloc] init];
    self.statusMenuItem = [[NSMenuItem alloc] initWithTitle:@"Status: Checking…"
                                                     action:nil
                                              keyEquivalent:@""];
    [menu addItem:self.statusMenuItem];
    self.permissionMenuItem = [[NSMenuItem alloc] initWithTitle:@"Permissions: Checking…"
                                                         action:nil
                                                  keyEquivalent:@""];
    [menu addItem:self.permissionMenuItem];
    [menu addItem:NSMenuItem.separatorItem];

    self.startMenuItem = [[NSMenuItem alloc] initWithTitle:@"Start Gateway"
                                                    action:@selector(startGateway:)
                                             keyEquivalent:@""];
    self.startMenuItem.target = self;
    [menu addItem:self.startMenuItem];

    self.stopMenuItem = [[NSMenuItem alloc] initWithTitle:@"Stop Gateway"
                                                   action:@selector(stopGateway:)
                                            keyEquivalent:@""];
    self.stopMenuItem.target = self;
    [menu addItem:self.stopMenuItem];

    [menu addItem:NSMenuItem.separatorItem];
    NSMenuItem *requestPermissionsItem =
        [[NSMenuItem alloc] initWithTitle:@"Request macOS Permissions…"
                                  action:@selector(requestPermissions:)
                           keyEquivalent:@""];
    requestPermissionsItem.target = self;
    [menu addItem:requestPermissionsItem];

    NSMenuItem *copyURLItem = [[NSMenuItem alloc] initWithTitle:@"Copy URL"
                                                         action:@selector(copyURL:)
                                                  keyEquivalent:@""];
    copyURLItem.target = self;
    [menu addItem:copyURLItem];

    NSMenuItem *copyTokenItem = [[NSMenuItem alloc] initWithTitle:@"Copy Access Token"
                                                           action:@selector(copyToken:)
                                                    keyEquivalent:@""];
    copyTokenItem.target = self;
    [menu addItem:copyTokenItem];

    NSMenuItem *regenerateTokenItem =
        [[NSMenuItem alloc] initWithTitle:@"Regenerate Access Token…"
                                  action:@selector(regenerateToken:)
                           keyEquivalent:@""];
    regenerateTokenItem.target = self;
    [menu addItem:regenerateTokenItem];

    [menu addItem:NSMenuItem.separatorItem];
    NSMenuItem *quitItem = [[NSMenuItem alloc] initWithTitle:@"Quit RustDesk LAN"
                                                      action:@selector(quitApplication:)
                                               keyEquivalent:@"q"];
    quitItem.target = self;
    [menu addItem:quitItem];
    self.statusItem.menu = menu;
}

- (void)refreshStatus {
    BOOL running = [self gatewayIsRunning];
    self.statusMenuItem.title = running
        ? [NSString stringWithFormat:@"Status: Running at http://%@", self.bindAddress]
        : @"Status: Stopped";
    self.startMenuItem.enabled = !running;
    self.stopMenuItem.enabled = running;
    self.permissionMenuItem.title = [NSString
        stringWithFormat:@"Permissions: Screen %@ · Control %@",
                         rustdesk_lan_screen_recording_allowed() ? @"On" : @"Off",
                         rustdesk_lan_accessibility_allowed() ? @"On" : @"Off"];
    self.statusItem.button.toolTip =
        running ? @"RustDesk LAN — Running" : @"RustDesk LAN — Stopped";
    NSImage *image = [NSImage imageWithSystemSymbolName:(running ? @"display.2" : @"display")
                               accessibilityDescription:@"RustDesk LAN"];
    image.template = YES;
    self.statusItem.button.image = image;
    if (image == nil) {
        self.statusItem.button.title = @"RD";
    }
}

- (void)requestPermissions:(id)sender {
    (void)sender;
    rustdesk_lan_request_permissions();
    [self refreshStatus];
}

- (void)startGateway:(id)sender {
    (void)sender;
    [self runControl:@"start-macos.sh"];
    [self refreshStatus];
}

- (void)stopGateway:(id)sender {
    (void)sender;
    [self runControl:@"stop-macos.sh"];
    [self refreshStatus];
}

- (void)copyURL:(id)sender {
    (void)sender;
    [self copyToPasteboard:[NSString stringWithFormat:@"http://%@", self.bindAddress]];
}

- (void)copyToken:(id)sender {
    (void)sender;
    NSURL *tokenURL = [self.supportDirectory URLByAppendingPathComponent:@"access-token"];
    NSError *error = nil;
    NSString *token = [NSString stringWithContentsOfURL:tokenURL
                                               encoding:NSUTF8StringEncoding
                                                  error:&error];
    if (token == nil) {
        (void)error;
        NSBeep();
        return;
    }
    [self copyToPasteboard:[token stringByTrimmingCharactersInSet:
                                      NSCharacterSet.whitespaceAndNewlineCharacterSet]];
}

- (void)regenerateToken:(id)sender {
    (void)sender;
    [NSApp activateIgnoringOtherApps:YES];
    NSAlert *confirmation = [[NSAlert alloc] init];
    confirmation.messageText = @"Regenerate the RustDesk LAN access token?";
    confirmation.informativeText =
        @"Existing browser sessions will be disconnected. The new persistent token will be copied to the clipboard.";
    [confirmation addButtonWithTitle:@"Regenerate Token"];
    [confirmation addButtonWithTitle:@"Cancel"];
    if ([confirmation runModal] != NSAlertFirstButtonReturn) {
        return;
    }

    if ([self runControl:@"regenerate-token-macos.sh"] != 0) {
        NSAlert *failure = [[NSAlert alloc] init];
        failure.messageText = @"The access token could not be regenerated.";
        failure.informativeText =
            @"The operation did not complete successfully. Use Copy Access Token to retrieve the token currently on disk, then check the RustDesk LAN logs.";
        [failure runModal];
        return;
    }

    [self copyToken:nil];
    [self refreshStatus];
    NSAlert *success = [[NSAlert alloc] init];
    success.messageText = @"Access token regenerated";
    success.informativeText =
        @"The new token is saved for future launches and has been copied to the clipboard.";
    [success runModal];
}

- (void)quitApplication:(id)sender {
    (void)sender;
    self.terminating = YES;
    [self runControl:@"stop-macos.sh"];
    [NSApp terminate:nil];
}

- (void)copyToPasteboard:(NSString *)value {
    [NSPasteboard.generalPasteboard clearContents];
    [NSPasteboard.generalPasteboard setString:value forType:NSPasteboardTypeString];
}

- (int)runControl:(NSString *)name {
    NSURL *scriptURL = [[[self.appDirectory URLByAppendingPathComponent:@"Contents"
                                                            isDirectory:YES]
        URLByAppendingPathComponent:@"Resources" isDirectory:YES]
        URLByAppendingPathComponent:name];
    NSTask *task = [[NSTask alloc] init];
    task.executableURL = scriptURL;
    NSMutableDictionary<NSString *, NSString *> *environment =
        [NSProcessInfo.processInfo.environment mutableCopy];
    environment[@"RUSTDESK_LAN_MENU_CONTROLLER"] = @"1";
    environment[@"RUSTDESK_LAN_BIND"] = self.bindAddress;
    task.environment = environment;
    task.standardOutput = NSFileHandle.fileHandleWithNullDevice;
    task.standardError = NSFileHandle.fileHandleWithNullDevice;
    NSError *error = nil;
    if (![task launchAndReturnError:&error]) {
        (void)error;
        NSBeep();
        return -1;
    }
    [task waitUntilExit];
    return task.terminationStatus;
}

- (BOOL)gatewayIsRunning {
    NSURL *pidURL = [self.supportDirectory URLByAppendingPathComponent:@"rustdesk-lan.pid"];
    NSString *contents = [NSString stringWithContentsOfURL:pidURL
                                                  encoding:NSUTF8StringEncoding
                                                     error:nil];
    pid_t processID = (pid_t)[contents integerValue];
    if (processID <= 0) {
        return NO;
    }
    return kill(processID, 0) == 0 || errno == EPERM;
}

@end

int rustdesk_lan_run_menu_controller(void) {
    @autoreleasepool {
        NSApplication *application = NSApplication.sharedApplication;
        RustDeskLANMenuDelegate *delegate = [[RustDeskLANMenuDelegate alloc] init];
        application.delegate = delegate;
        [application run];
    }
    return 0;
}
