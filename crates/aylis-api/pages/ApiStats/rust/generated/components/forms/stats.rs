
/// O form frmStats: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmStats {
    pub form: Form,
    pub httpApi: HttpClient,
    pub tmrRefresh: Timer,
    pub cdsRoutes: ClientDataSet,
    pub cdsRoutesRoute: Field,
    pub cdsRoutesRequests: Field,
    pub cdsRoutesRefused: Field,
    pub cdsRoutesFailed: Field,
    pub cdsRoutesCached: Field,
    pub cdsRoutesAverage: Field,
    pub cdsRoutesP95: Field,
    pub cdsRoutesMax: Field,
    pub cdsRoutesReceived: Field,
    pub cdsRoutesSent: Field,
    pub cdsRoutesConnections: Field,
    pub cdsRoutesMessages: Field,
    pub cdsRoutesCode: Field,
    pub cdsCalls: ClientDataSet,
    pub cdsCallsId: Field,
    pub cdsCallsMoment: Field,
    pub cdsCallsIp: Field,
    pub cdsCallsUser: Field,
    pub cdsCallsStatus: Field,
    pub cdsCallsMs: Field,
    pub cdsCallsReceived: Field,
    pub cdsCallsSent: Field,
    pub cdsCallsPath: Field,
    pub cdsPools: ClientDataSet,
    pub cdsPoolsDatabase: Field,
    pub cdsPoolsOpen: Field,
    pub cdsPoolsIdle: Field,
    pub cdsPoolsSize: Field,
    pub cdsPoolsWaiting: Field,
    pub cdsPoolsWaited: Field,
    pub cdsPoolsWaitMs: Field,
    pub cdsPoolsTimeouts: Field,
    pub cdsPoolsFailed: Field,
    pub cdsPoolsCommits: Field,
    pub cdsPoolsRollbacks: Field,
    pub cdsStatements: ClientDataSet,
    pub cdsStatementsKey: Field,
    pub cdsStatementsSql: Field,
    pub cdsStatementsSource: Field,
    pub cdsStatementsDatabase: Field,
    pub cdsStatementsCount: Field,
    pub cdsStatementsErrors: Field,
    pub cdsStatementsRows: Field,
    pub cdsStatementsTotal: Field,
    pub cdsStatementsAverage: Field,
    pub cdsStatementsMax: Field,
    pub dsRoutes: DataSource,
    pub dsCalls: DataSource,
    pub synCharts: ChartSync,
    pub dsPools: DataSource,
    pub dsStatements: DataSource,
    pub pnlTop: Panel,
    pub lblSince: Label,
    pub lblTitle: Label,
    pub pnlToken: Panel,
    pub lblToken: Label,
    pub layToken: Layout,
    pub btnToken: Button,
    pub edtToken: Edit,
    pub lblError: Label,
    pub pnlCalls: Panel,
    pub layCalls: Layout,
    pub btnBack: Button,
    pub btnReload: Button,
    pub lblCalls: Label,
    pub lblCallsNote: Label,
    pub btnMore: Button,
    pub grdCalls: DataGrid,
    pub sbPage: ScrollBox,
    pub segPeriod: SegmentedControl,
    pub grdCards: GridLayout,
    pub kpiRequests: KpiCard,
    pub kpiFailed: KpiCard,
    pub kpiAverage: KpiCard,
    pub kpiSlow: KpiCard,
    pub kpiRunning: KpiCard,
    pub kpiSent: KpiCard,
    pub kpiReceived: KpiCard,
    pub layGroup: Layout,
    pub segGroup: SegmentedControl,
    pub lblGroup: Label,
    pub chtRequests: Chart,
    pub grdCharts: GridLayout,
    pub chtNetwork: Chart,
    pub chtTimes: Chart,
    pub layRoutes: Layout,
    pub btnCalls: Button,
    pub lblRoutes: Label,
    pub grdRoutes: DataGrid,
    pub layDatabase: Layout,
    pub lblPools: Label,
    pub grdPools: DataGrid,
    pub lblStatements: Label,
    pub grdStatements: DataGrid,
    pub data: super::stats::Data,
}

/// Os componentes do frmStats sem o estado, para o código fora dos handlers
/// (`FrmStats::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmStatsComponents {
    pub form: Form,
    pub httpApi: HttpClient,
    pub tmrRefresh: Timer,
    pub cdsRoutes: ClientDataSet,
    pub cdsRoutesRoute: Field,
    pub cdsRoutesRequests: Field,
    pub cdsRoutesRefused: Field,
    pub cdsRoutesFailed: Field,
    pub cdsRoutesCached: Field,
    pub cdsRoutesAverage: Field,
    pub cdsRoutesP95: Field,
    pub cdsRoutesMax: Field,
    pub cdsRoutesReceived: Field,
    pub cdsRoutesSent: Field,
    pub cdsRoutesConnections: Field,
    pub cdsRoutesMessages: Field,
    pub cdsRoutesCode: Field,
    pub cdsCalls: ClientDataSet,
    pub cdsCallsId: Field,
    pub cdsCallsMoment: Field,
    pub cdsCallsIp: Field,
    pub cdsCallsUser: Field,
    pub cdsCallsStatus: Field,
    pub cdsCallsMs: Field,
    pub cdsCallsReceived: Field,
    pub cdsCallsSent: Field,
    pub cdsCallsPath: Field,
    pub cdsPools: ClientDataSet,
    pub cdsPoolsDatabase: Field,
    pub cdsPoolsOpen: Field,
    pub cdsPoolsIdle: Field,
    pub cdsPoolsSize: Field,
    pub cdsPoolsWaiting: Field,
    pub cdsPoolsWaited: Field,
    pub cdsPoolsWaitMs: Field,
    pub cdsPoolsTimeouts: Field,
    pub cdsPoolsFailed: Field,
    pub cdsPoolsCommits: Field,
    pub cdsPoolsRollbacks: Field,
    pub cdsStatements: ClientDataSet,
    pub cdsStatementsKey: Field,
    pub cdsStatementsSql: Field,
    pub cdsStatementsSource: Field,
    pub cdsStatementsDatabase: Field,
    pub cdsStatementsCount: Field,
    pub cdsStatementsErrors: Field,
    pub cdsStatementsRows: Field,
    pub cdsStatementsTotal: Field,
    pub cdsStatementsAverage: Field,
    pub cdsStatementsMax: Field,
    pub dsRoutes: DataSource,
    pub dsCalls: DataSource,
    pub synCharts: ChartSync,
    pub dsPools: DataSource,
    pub dsStatements: DataSource,
    pub pnlTop: Panel,
    pub lblSince: Label,
    pub lblTitle: Label,
    pub pnlToken: Panel,
    pub lblToken: Label,
    pub layToken: Layout,
    pub btnToken: Button,
    pub edtToken: Edit,
    pub lblError: Label,
    pub pnlCalls: Panel,
    pub layCalls: Layout,
    pub btnBack: Button,
    pub btnReload: Button,
    pub lblCalls: Label,
    pub lblCallsNote: Label,
    pub btnMore: Button,
    pub grdCalls: DataGrid,
    pub sbPage: ScrollBox,
    pub segPeriod: SegmentedControl,
    pub grdCards: GridLayout,
    pub kpiRequests: KpiCard,
    pub kpiFailed: KpiCard,
    pub kpiAverage: KpiCard,
    pub kpiSlow: KpiCard,
    pub kpiRunning: KpiCard,
    pub kpiSent: KpiCard,
    pub kpiReceived: KpiCard,
    pub layGroup: Layout,
    pub segGroup: SegmentedControl,
    pub lblGroup: Label,
    pub chtRequests: Chart,
    pub grdCharts: GridLayout,
    pub chtNetwork: Chart,
    pub chtTimes: Chart,
    pub layRoutes: Layout,
    pub btnCalls: Button,
    pub lblRoutes: Label,
    pub grdRoutes: DataGrid,
    pub layDatabase: Layout,
    pub lblPools: Label,
    pub grdPools: DataGrid,
    pub lblStatements: Label,
    pub grdStatements: DataGrid,
}

impl std::ops::Deref for FrmStats {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmStats {
    /// Monta a instância de um frmStats recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            httpApi: HttpClient { id: handles::resolve(ui, root, "httpApi", "HttpClient", &mut problems) },
            tmrRefresh: Timer { id: handles::resolve(ui, root, "tmrRefresh", "Timer", &mut problems) },
            cdsRoutes: ClientDataSet { id: handles::resolve(ui, root, "cdsRoutes", "ClientDataSet", &mut problems) },
            cdsRoutesRoute: Field { id: handles::resolve(ui, root, "cdsRoutesRoute", "Field", &mut problems) },
            cdsRoutesRequests: Field { id: handles::resolve(ui, root, "cdsRoutesRequests", "Field", &mut problems) },
            cdsRoutesRefused: Field { id: handles::resolve(ui, root, "cdsRoutesRefused", "Field", &mut problems) },
            cdsRoutesFailed: Field { id: handles::resolve(ui, root, "cdsRoutesFailed", "Field", &mut problems) },
            cdsRoutesCached: Field { id: handles::resolve(ui, root, "cdsRoutesCached", "Field", &mut problems) },
            cdsRoutesAverage: Field { id: handles::resolve(ui, root, "cdsRoutesAverage", "Field", &mut problems) },
            cdsRoutesP95: Field { id: handles::resolve(ui, root, "cdsRoutesP95", "Field", &mut problems) },
            cdsRoutesMax: Field { id: handles::resolve(ui, root, "cdsRoutesMax", "Field", &mut problems) },
            cdsRoutesReceived: Field { id: handles::resolve(ui, root, "cdsRoutesReceived", "Field", &mut problems) },
            cdsRoutesSent: Field { id: handles::resolve(ui, root, "cdsRoutesSent", "Field", &mut problems) },
            cdsRoutesConnections: Field { id: handles::resolve(ui, root, "cdsRoutesConnections", "Field", &mut problems) },
            cdsRoutesMessages: Field { id: handles::resolve(ui, root, "cdsRoutesMessages", "Field", &mut problems) },
            cdsRoutesCode: Field { id: handles::resolve(ui, root, "cdsRoutesCode", "Field", &mut problems) },
            cdsCalls: ClientDataSet { id: handles::resolve(ui, root, "cdsCalls", "ClientDataSet", &mut problems) },
            cdsCallsId: Field { id: handles::resolve(ui, root, "cdsCallsId", "Field", &mut problems) },
            cdsCallsMoment: Field { id: handles::resolve(ui, root, "cdsCallsMoment", "Field", &mut problems) },
            cdsCallsIp: Field { id: handles::resolve(ui, root, "cdsCallsIp", "Field", &mut problems) },
            cdsCallsUser: Field { id: handles::resolve(ui, root, "cdsCallsUser", "Field", &mut problems) },
            cdsCallsStatus: Field { id: handles::resolve(ui, root, "cdsCallsStatus", "Field", &mut problems) },
            cdsCallsMs: Field { id: handles::resolve(ui, root, "cdsCallsMs", "Field", &mut problems) },
            cdsCallsReceived: Field { id: handles::resolve(ui, root, "cdsCallsReceived", "Field", &mut problems) },
            cdsCallsSent: Field { id: handles::resolve(ui, root, "cdsCallsSent", "Field", &mut problems) },
            cdsCallsPath: Field { id: handles::resolve(ui, root, "cdsCallsPath", "Field", &mut problems) },
            cdsPools: ClientDataSet { id: handles::resolve(ui, root, "cdsPools", "ClientDataSet", &mut problems) },
            cdsPoolsDatabase: Field { id: handles::resolve(ui, root, "cdsPoolsDatabase", "Field", &mut problems) },
            cdsPoolsOpen: Field { id: handles::resolve(ui, root, "cdsPoolsOpen", "Field", &mut problems) },
            cdsPoolsIdle: Field { id: handles::resolve(ui, root, "cdsPoolsIdle", "Field", &mut problems) },
            cdsPoolsSize: Field { id: handles::resolve(ui, root, "cdsPoolsSize", "Field", &mut problems) },
            cdsPoolsWaiting: Field { id: handles::resolve(ui, root, "cdsPoolsWaiting", "Field", &mut problems) },
            cdsPoolsWaited: Field { id: handles::resolve(ui, root, "cdsPoolsWaited", "Field", &mut problems) },
            cdsPoolsWaitMs: Field { id: handles::resolve(ui, root, "cdsPoolsWaitMs", "Field", &mut problems) },
            cdsPoolsTimeouts: Field { id: handles::resolve(ui, root, "cdsPoolsTimeouts", "Field", &mut problems) },
            cdsPoolsFailed: Field { id: handles::resolve(ui, root, "cdsPoolsFailed", "Field", &mut problems) },
            cdsPoolsCommits: Field { id: handles::resolve(ui, root, "cdsPoolsCommits", "Field", &mut problems) },
            cdsPoolsRollbacks: Field { id: handles::resolve(ui, root, "cdsPoolsRollbacks", "Field", &mut problems) },
            cdsStatements: ClientDataSet { id: handles::resolve(ui, root, "cdsStatements", "ClientDataSet", &mut problems) },
            cdsStatementsKey: Field { id: handles::resolve(ui, root, "cdsStatementsKey", "Field", &mut problems) },
            cdsStatementsSql: Field { id: handles::resolve(ui, root, "cdsStatementsSql", "Field", &mut problems) },
            cdsStatementsSource: Field { id: handles::resolve(ui, root, "cdsStatementsSource", "Field", &mut problems) },
            cdsStatementsDatabase: Field { id: handles::resolve(ui, root, "cdsStatementsDatabase", "Field", &mut problems) },
            cdsStatementsCount: Field { id: handles::resolve(ui, root, "cdsStatementsCount", "Field", &mut problems) },
            cdsStatementsErrors: Field { id: handles::resolve(ui, root, "cdsStatementsErrors", "Field", &mut problems) },
            cdsStatementsRows: Field { id: handles::resolve(ui, root, "cdsStatementsRows", "Field", &mut problems) },
            cdsStatementsTotal: Field { id: handles::resolve(ui, root, "cdsStatementsTotal", "Field", &mut problems) },
            cdsStatementsAverage: Field { id: handles::resolve(ui, root, "cdsStatementsAverage", "Field", &mut problems) },
            cdsStatementsMax: Field { id: handles::resolve(ui, root, "cdsStatementsMax", "Field", &mut problems) },
            dsRoutes: DataSource { id: handles::resolve(ui, root, "dsRoutes", "DataSource", &mut problems) },
            dsCalls: DataSource { id: handles::resolve(ui, root, "dsCalls", "DataSource", &mut problems) },
            synCharts: ChartSync { id: handles::resolve(ui, root, "synCharts", "ChartSync", &mut problems) },
            dsPools: DataSource { id: handles::resolve(ui, root, "dsPools", "DataSource", &mut problems) },
            dsStatements: DataSource { id: handles::resolve(ui, root, "dsStatements", "DataSource", &mut problems) },
            pnlTop: Panel { id: handles::resolve(ui, root, "pnlTop", "Panel", &mut problems) },
            lblSince: Label { id: handles::resolve(ui, root, "lblSince", "Label", &mut problems) },
            lblTitle: Label { id: handles::resolve(ui, root, "lblTitle", "Label", &mut problems) },
            pnlToken: Panel { id: handles::resolve(ui, root, "pnlToken", "Panel", &mut problems) },
            lblToken: Label { id: handles::resolve(ui, root, "lblToken", "Label", &mut problems) },
            layToken: Layout { id: handles::resolve(ui, root, "layToken", "Layout", &mut problems) },
            btnToken: Button { id: handles::resolve(ui, root, "btnToken", "Button", &mut problems) },
            edtToken: Edit { id: handles::resolve(ui, root, "edtToken", "Edit", &mut problems) },
            lblError: Label { id: handles::resolve(ui, root, "lblError", "Label", &mut problems) },
            pnlCalls: Panel { id: handles::resolve(ui, root, "pnlCalls", "Panel", &mut problems) },
            layCalls: Layout { id: handles::resolve(ui, root, "layCalls", "Layout", &mut problems) },
            btnBack: Button { id: handles::resolve(ui, root, "btnBack", "Button", &mut problems) },
            btnReload: Button { id: handles::resolve(ui, root, "btnReload", "Button", &mut problems) },
            lblCalls: Label { id: handles::resolve(ui, root, "lblCalls", "Label", &mut problems) },
            lblCallsNote: Label { id: handles::resolve(ui, root, "lblCallsNote", "Label", &mut problems) },
            btnMore: Button { id: handles::resolve(ui, root, "btnMore", "Button", &mut problems) },
            grdCalls: DataGrid { id: handles::resolve(ui, root, "grdCalls", "DataGrid", &mut problems) },
            sbPage: ScrollBox { id: handles::resolve(ui, root, "sbPage", "ScrollBox", &mut problems) },
            segPeriod: SegmentedControl { id: handles::resolve(ui, root, "segPeriod", "SegmentedControl", &mut problems) },
            grdCards: GridLayout { id: handles::resolve(ui, root, "grdCards", "GridLayout", &mut problems) },
            kpiRequests: KpiCard { id: handles::resolve(ui, root, "kpiRequests", "KpiCard", &mut problems) },
            kpiFailed: KpiCard { id: handles::resolve(ui, root, "kpiFailed", "KpiCard", &mut problems) },
            kpiAverage: KpiCard { id: handles::resolve(ui, root, "kpiAverage", "KpiCard", &mut problems) },
            kpiSlow: KpiCard { id: handles::resolve(ui, root, "kpiSlow", "KpiCard", &mut problems) },
            kpiRunning: KpiCard { id: handles::resolve(ui, root, "kpiRunning", "KpiCard", &mut problems) },
            kpiSent: KpiCard { id: handles::resolve(ui, root, "kpiSent", "KpiCard", &mut problems) },
            kpiReceived: KpiCard { id: handles::resolve(ui, root, "kpiReceived", "KpiCard", &mut problems) },
            layGroup: Layout { id: handles::resolve(ui, root, "layGroup", "Layout", &mut problems) },
            segGroup: SegmentedControl { id: handles::resolve(ui, root, "segGroup", "SegmentedControl", &mut problems) },
            lblGroup: Label { id: handles::resolve(ui, root, "lblGroup", "Label", &mut problems) },
            chtRequests: Chart { id: handles::resolve(ui, root, "chtRequests", "Chart", &mut problems) },
            grdCharts: GridLayout { id: handles::resolve(ui, root, "grdCharts", "GridLayout", &mut problems) },
            chtNetwork: Chart { id: handles::resolve(ui, root, "chtNetwork", "Chart", &mut problems) },
            chtTimes: Chart { id: handles::resolve(ui, root, "chtTimes", "Chart", &mut problems) },
            layRoutes: Layout { id: handles::resolve(ui, root, "layRoutes", "Layout", &mut problems) },
            btnCalls: Button { id: handles::resolve(ui, root, "btnCalls", "Button", &mut problems) },
            lblRoutes: Label { id: handles::resolve(ui, root, "lblRoutes", "Label", &mut problems) },
            grdRoutes: DataGrid { id: handles::resolve(ui, root, "grdRoutes", "DataGrid", &mut problems) },
            layDatabase: Layout { id: handles::resolve(ui, root, "layDatabase", "Layout", &mut problems) },
            lblPools: Label { id: handles::resolve(ui, root, "lblPools", "Label", &mut problems) },
            grdPools: DataGrid { id: handles::resolve(ui, root, "grdPools", "DataGrid", &mut problems) },
            lblStatements: Label { id: handles::resolve(ui, root, "lblStatements", "Label", &mut problems) },
            grdStatements: DataGrid { id: handles::resolve(ui, root, "grdStatements", "DataGrid", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmStats não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmStatsComponents {
            form: instance.form,
            httpApi: instance.httpApi,
            tmrRefresh: instance.tmrRefresh,
            cdsRoutes: instance.cdsRoutes,
            cdsRoutesRoute: instance.cdsRoutesRoute,
            cdsRoutesRequests: instance.cdsRoutesRequests,
            cdsRoutesRefused: instance.cdsRoutesRefused,
            cdsRoutesFailed: instance.cdsRoutesFailed,
            cdsRoutesCached: instance.cdsRoutesCached,
            cdsRoutesAverage: instance.cdsRoutesAverage,
            cdsRoutesP95: instance.cdsRoutesP95,
            cdsRoutesMax: instance.cdsRoutesMax,
            cdsRoutesReceived: instance.cdsRoutesReceived,
            cdsRoutesSent: instance.cdsRoutesSent,
            cdsRoutesConnections: instance.cdsRoutesConnections,
            cdsRoutesMessages: instance.cdsRoutesMessages,
            cdsRoutesCode: instance.cdsRoutesCode,
            cdsCalls: instance.cdsCalls,
            cdsCallsId: instance.cdsCallsId,
            cdsCallsMoment: instance.cdsCallsMoment,
            cdsCallsIp: instance.cdsCallsIp,
            cdsCallsUser: instance.cdsCallsUser,
            cdsCallsStatus: instance.cdsCallsStatus,
            cdsCallsMs: instance.cdsCallsMs,
            cdsCallsReceived: instance.cdsCallsReceived,
            cdsCallsSent: instance.cdsCallsSent,
            cdsCallsPath: instance.cdsCallsPath,
            cdsPools: instance.cdsPools,
            cdsPoolsDatabase: instance.cdsPoolsDatabase,
            cdsPoolsOpen: instance.cdsPoolsOpen,
            cdsPoolsIdle: instance.cdsPoolsIdle,
            cdsPoolsSize: instance.cdsPoolsSize,
            cdsPoolsWaiting: instance.cdsPoolsWaiting,
            cdsPoolsWaited: instance.cdsPoolsWaited,
            cdsPoolsWaitMs: instance.cdsPoolsWaitMs,
            cdsPoolsTimeouts: instance.cdsPoolsTimeouts,
            cdsPoolsFailed: instance.cdsPoolsFailed,
            cdsPoolsCommits: instance.cdsPoolsCommits,
            cdsPoolsRollbacks: instance.cdsPoolsRollbacks,
            cdsStatements: instance.cdsStatements,
            cdsStatementsKey: instance.cdsStatementsKey,
            cdsStatementsSql: instance.cdsStatementsSql,
            cdsStatementsSource: instance.cdsStatementsSource,
            cdsStatementsDatabase: instance.cdsStatementsDatabase,
            cdsStatementsCount: instance.cdsStatementsCount,
            cdsStatementsErrors: instance.cdsStatementsErrors,
            cdsStatementsRows: instance.cdsStatementsRows,
            cdsStatementsTotal: instance.cdsStatementsTotal,
            cdsStatementsAverage: instance.cdsStatementsAverage,
            cdsStatementsMax: instance.cdsStatementsMax,
            dsRoutes: instance.dsRoutes,
            dsCalls: instance.dsCalls,
            synCharts: instance.synCharts,
            dsPools: instance.dsPools,
            dsStatements: instance.dsStatements,
            pnlTop: instance.pnlTop,
            lblSince: instance.lblSince,
            lblTitle: instance.lblTitle,
            pnlToken: instance.pnlToken,
            lblToken: instance.lblToken,
            layToken: instance.layToken,
            btnToken: instance.btnToken,
            edtToken: instance.edtToken,
            lblError: instance.lblError,
            pnlCalls: instance.pnlCalls,
            layCalls: instance.layCalls,
            btnBack: instance.btnBack,
            btnReload: instance.btnReload,
            lblCalls: instance.lblCalls,
            lblCallsNote: instance.lblCallsNote,
            btnMore: instance.btnMore,
            grdCalls: instance.grdCalls,
            sbPage: instance.sbPage,
            segPeriod: instance.segPeriod,
            grdCards: instance.grdCards,
            kpiRequests: instance.kpiRequests,
            kpiFailed: instance.kpiFailed,
            kpiAverage: instance.kpiAverage,
            kpiSlow: instance.kpiSlow,
            kpiRunning: instance.kpiRunning,
            kpiSent: instance.kpiSent,
            kpiReceived: instance.kpiReceived,
            layGroup: instance.layGroup,
            segGroup: instance.segGroup,
            lblGroup: instance.lblGroup,
            chtRequests: instance.chtRequests,
            grdCharts: instance.grdCharts,
            chtNetwork: instance.chtNetwork,
            chtTimes: instance.chtTimes,
            layRoutes: instance.layRoutes,
            btnCalls: instance.btnCalls,
            lblRoutes: instance.lblRoutes,
            grdRoutes: instance.grdRoutes,
            layDatabase: instance.layDatabase,
            lblPools: instance.lblPools,
            grdPools: instance.grdPools,
            lblStatements: instance.lblStatements,
            grdStatements: instance.grdStatements,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmStats aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmStats chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmStatsComponents> {
        ui.form_components(ui.find_path("frmStats")?)
    }

    /// Cria o frmStats (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmStats")
    }

    /// Cria mais um frmStats dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmStats`, `frmStats2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmStatsComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmStats")?;
        let name = ui.free_name_in(parent, "frmStats");
        if let Err(e) = ui.set_name(root, &name).and_then(|_| ui.set_parent(root, Some(parent))) {
            ui.free(root);
            return Err(e);
        }
        // Como o componente Frame: sem `fill` próprio, transparente (G05).
        if matches!(ui.get_prop(root, "fill"), Ok(aylis::prelude::PropValue::Null)) {
            let _ = ui.set_prop(root, "fill", aylis::prelude::Color::TRANSPARENT);
        }
        ui.form_components(root).ok_or(aylis::prelude::Error::InvalidId)
    }

    /// Os componentes de uma instância do frmStats (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmStatsComponents> {
        ui.form_components(root)
    }

    /// O frmStats aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmStats, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmStats> {
        ui.form_instance(ui.find_path("frmStats")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmStats> {
        let form = ui.find_path("frmStats")?;
        ui.form_instance_mut(form)
    }

    /// O Button deste form com o nome (`None` se não há um Button com ele).
    pub fn find_button(&self, name: &str) -> Option<Button> {
        match name {
            "btnToken" => Some(self.btnToken),
            "btnBack" => Some(self.btnBack),
            "btnReload" => Some(self.btnReload),
            "btnMore" => Some(self.btnMore),
            "btnCalls" => Some(self.btnCalls),
            _ => None,
        }
    }

    /// O Button que disparou o evento (`None` se o `sender` não é um Button deste form).
    pub fn sender_as_button(&self, ui: &Ui, sender: ComponentId) -> Option<Button> {
        self.find_button(ui.name(sender)?)
    }

    /// O Chart deste form com o nome (`None` se não há um Chart com ele).
    pub fn find_chart(&self, name: &str) -> Option<Chart> {
        match name {
            "chtRequests" => Some(self.chtRequests),
            "chtNetwork" => Some(self.chtNetwork),
            "chtTimes" => Some(self.chtTimes),
            _ => None,
        }
    }

    /// O Chart que disparou o evento (`None` se o `sender` não é um Chart deste form).
    pub fn sender_as_chart(&self, ui: &Ui, sender: ComponentId) -> Option<Chart> {
        self.find_chart(ui.name(sender)?)
    }

    /// O ChartSync deste form com o nome (`None` se não há um ChartSync com ele).
    pub fn find_chart_sync(&self, name: &str) -> Option<ChartSync> {
        match name {
            "synCharts" => Some(self.synCharts),
            _ => None,
        }
    }

    /// O ChartSync que disparou o evento (`None` se o `sender` não é um ChartSync deste form).
    pub fn sender_as_chart_sync(&self, ui: &Ui, sender: ComponentId) -> Option<ChartSync> {
        self.find_chart_sync(ui.name(sender)?)
    }

    /// O ClientDataSet deste form com o nome (`None` se não há um ClientDataSet com ele).
    pub fn find_client_data_set(&self, name: &str) -> Option<ClientDataSet> {
        match name {
            "cdsRoutes" => Some(self.cdsRoutes),
            "cdsCalls" => Some(self.cdsCalls),
            "cdsPools" => Some(self.cdsPools),
            "cdsStatements" => Some(self.cdsStatements),
            _ => None,
        }
    }

    /// O ClientDataSet que disparou o evento (`None` se o `sender` não é um ClientDataSet deste form).
    pub fn sender_as_client_data_set(&self, ui: &Ui, sender: ComponentId) -> Option<ClientDataSet> {
        self.find_client_data_set(ui.name(sender)?)
    }

    /// O DataGrid deste form com o nome (`None` se não há um DataGrid com ele).
    pub fn find_data_grid(&self, name: &str) -> Option<DataGrid> {
        match name {
            "grdCalls" => Some(self.grdCalls),
            "grdRoutes" => Some(self.grdRoutes),
            "grdPools" => Some(self.grdPools),
            "grdStatements" => Some(self.grdStatements),
            _ => None,
        }
    }

    /// O DataGrid que disparou o evento (`None` se o `sender` não é um DataGrid deste form).
    pub fn sender_as_data_grid(&self, ui: &Ui, sender: ComponentId) -> Option<DataGrid> {
        self.find_data_grid(ui.name(sender)?)
    }

    /// O DataSource deste form com o nome (`None` se não há um DataSource com ele).
    pub fn find_data_source(&self, name: &str) -> Option<DataSource> {
        match name {
            "dsRoutes" => Some(self.dsRoutes),
            "dsCalls" => Some(self.dsCalls),
            "dsPools" => Some(self.dsPools),
            "dsStatements" => Some(self.dsStatements),
            _ => None,
        }
    }

    /// O DataSource que disparou o evento (`None` se o `sender` não é um DataSource deste form).
    pub fn sender_as_data_source(&self, ui: &Ui, sender: ComponentId) -> Option<DataSource> {
        self.find_data_source(ui.name(sender)?)
    }

    /// O Edit deste form com o nome (`None` se não há um Edit com ele).
    pub fn find_edit(&self, name: &str) -> Option<Edit> {
        match name {
            "edtToken" => Some(self.edtToken),
            _ => None,
        }
    }

    /// O Edit que disparou o evento (`None` se o `sender` não é um Edit deste form).
    pub fn sender_as_edit(&self, ui: &Ui, sender: ComponentId) -> Option<Edit> {
        self.find_edit(ui.name(sender)?)
    }

    /// O Field deste form com o nome (`None` se não há um Field com ele).
    pub fn find_field(&self, name: &str) -> Option<Field> {
        match name {
            "cdsRoutesRoute" => Some(self.cdsRoutesRoute),
            "cdsRoutesRequests" => Some(self.cdsRoutesRequests),
            "cdsRoutesRefused" => Some(self.cdsRoutesRefused),
            "cdsRoutesFailed" => Some(self.cdsRoutesFailed),
            "cdsRoutesCached" => Some(self.cdsRoutesCached),
            "cdsRoutesAverage" => Some(self.cdsRoutesAverage),
            "cdsRoutesP95" => Some(self.cdsRoutesP95),
            "cdsRoutesMax" => Some(self.cdsRoutesMax),
            "cdsRoutesReceived" => Some(self.cdsRoutesReceived),
            "cdsRoutesSent" => Some(self.cdsRoutesSent),
            "cdsRoutesConnections" => Some(self.cdsRoutesConnections),
            "cdsRoutesMessages" => Some(self.cdsRoutesMessages),
            "cdsRoutesCode" => Some(self.cdsRoutesCode),
            "cdsCallsId" => Some(self.cdsCallsId),
            "cdsCallsMoment" => Some(self.cdsCallsMoment),
            "cdsCallsIp" => Some(self.cdsCallsIp),
            "cdsCallsUser" => Some(self.cdsCallsUser),
            "cdsCallsStatus" => Some(self.cdsCallsStatus),
            "cdsCallsMs" => Some(self.cdsCallsMs),
            "cdsCallsReceived" => Some(self.cdsCallsReceived),
            "cdsCallsSent" => Some(self.cdsCallsSent),
            "cdsCallsPath" => Some(self.cdsCallsPath),
            "cdsPoolsDatabase" => Some(self.cdsPoolsDatabase),
            "cdsPoolsOpen" => Some(self.cdsPoolsOpen),
            "cdsPoolsIdle" => Some(self.cdsPoolsIdle),
            "cdsPoolsSize" => Some(self.cdsPoolsSize),
            "cdsPoolsWaiting" => Some(self.cdsPoolsWaiting),
            "cdsPoolsWaited" => Some(self.cdsPoolsWaited),
            "cdsPoolsWaitMs" => Some(self.cdsPoolsWaitMs),
            "cdsPoolsTimeouts" => Some(self.cdsPoolsTimeouts),
            "cdsPoolsFailed" => Some(self.cdsPoolsFailed),
            "cdsPoolsCommits" => Some(self.cdsPoolsCommits),
            "cdsPoolsRollbacks" => Some(self.cdsPoolsRollbacks),
            "cdsStatementsKey" => Some(self.cdsStatementsKey),
            "cdsStatementsSql" => Some(self.cdsStatementsSql),
            "cdsStatementsSource" => Some(self.cdsStatementsSource),
            "cdsStatementsDatabase" => Some(self.cdsStatementsDatabase),
            "cdsStatementsCount" => Some(self.cdsStatementsCount),
            "cdsStatementsErrors" => Some(self.cdsStatementsErrors),
            "cdsStatementsRows" => Some(self.cdsStatementsRows),
            "cdsStatementsTotal" => Some(self.cdsStatementsTotal),
            "cdsStatementsAverage" => Some(self.cdsStatementsAverage),
            "cdsStatementsMax" => Some(self.cdsStatementsMax),
            _ => None,
        }
    }

    /// O Field que disparou o evento (`None` se o `sender` não é um Field deste form).
    pub fn sender_as_field(&self, ui: &Ui, sender: ComponentId) -> Option<Field> {
        self.find_field(ui.name(sender)?)
    }

    /// O GridLayout deste form com o nome (`None` se não há um GridLayout com ele).
    pub fn find_grid_layout(&self, name: &str) -> Option<GridLayout> {
        match name {
            "grdCards" => Some(self.grdCards),
            "grdCharts" => Some(self.grdCharts),
            _ => None,
        }
    }

    /// O GridLayout que disparou o evento (`None` se o `sender` não é um GridLayout deste form).
    pub fn sender_as_grid_layout(&self, ui: &Ui, sender: ComponentId) -> Option<GridLayout> {
        self.find_grid_layout(ui.name(sender)?)
    }

    /// O HttpClient deste form com o nome (`None` se não há um HttpClient com ele).
    pub fn find_http_client(&self, name: &str) -> Option<HttpClient> {
        match name {
            "httpApi" => Some(self.httpApi),
            _ => None,
        }
    }

    /// O HttpClient que disparou o evento (`None` se o `sender` não é um HttpClient deste form).
    pub fn sender_as_http_client(&self, ui: &Ui, sender: ComponentId) -> Option<HttpClient> {
        self.find_http_client(ui.name(sender)?)
    }

    /// O KpiCard deste form com o nome (`None` se não há um KpiCard com ele).
    pub fn find_kpi_card(&self, name: &str) -> Option<KpiCard> {
        match name {
            "kpiRequests" => Some(self.kpiRequests),
            "kpiFailed" => Some(self.kpiFailed),
            "kpiAverage" => Some(self.kpiAverage),
            "kpiSlow" => Some(self.kpiSlow),
            "kpiRunning" => Some(self.kpiRunning),
            "kpiSent" => Some(self.kpiSent),
            "kpiReceived" => Some(self.kpiReceived),
            _ => None,
        }
    }

    /// O KpiCard que disparou o evento (`None` se o `sender` não é um KpiCard deste form).
    pub fn sender_as_kpi_card(&self, ui: &Ui, sender: ComponentId) -> Option<KpiCard> {
        self.find_kpi_card(ui.name(sender)?)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblSince" => Some(self.lblSince),
            "lblTitle" => Some(self.lblTitle),
            "lblToken" => Some(self.lblToken),
            "lblError" => Some(self.lblError),
            "lblCalls" => Some(self.lblCalls),
            "lblCallsNote" => Some(self.lblCallsNote),
            "lblGroup" => Some(self.lblGroup),
            "lblRoutes" => Some(self.lblRoutes),
            "lblPools" => Some(self.lblPools),
            "lblStatements" => Some(self.lblStatements),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O Layout deste form com o nome (`None` se não há um Layout com ele).
    pub fn find_layout(&self, name: &str) -> Option<Layout> {
        match name {
            "layToken" => Some(self.layToken),
            "layCalls" => Some(self.layCalls),
            "layGroup" => Some(self.layGroup),
            "layRoutes" => Some(self.layRoutes),
            "layDatabase" => Some(self.layDatabase),
            _ => None,
        }
    }

    /// O Layout que disparou o evento (`None` se o `sender` não é um Layout deste form).
    pub fn sender_as_layout(&self, ui: &Ui, sender: ComponentId) -> Option<Layout> {
        self.find_layout(ui.name(sender)?)
    }

    /// O Panel deste form com o nome (`None` se não há um Panel com ele).
    pub fn find_panel(&self, name: &str) -> Option<Panel> {
        match name {
            "pnlTop" => Some(self.pnlTop),
            "pnlToken" => Some(self.pnlToken),
            "pnlCalls" => Some(self.pnlCalls),
            _ => None,
        }
    }

    /// O Panel que disparou o evento (`None` se o `sender` não é um Panel deste form).
    pub fn sender_as_panel(&self, ui: &Ui, sender: ComponentId) -> Option<Panel> {
        self.find_panel(ui.name(sender)?)
    }

    /// O ScrollBox deste form com o nome (`None` se não há um ScrollBox com ele).
    pub fn find_scroll_box(&self, name: &str) -> Option<ScrollBox> {
        match name {
            "sbPage" => Some(self.sbPage),
            _ => None,
        }
    }

    /// O ScrollBox que disparou o evento (`None` se o `sender` não é um ScrollBox deste form).
    pub fn sender_as_scroll_box(&self, ui: &Ui, sender: ComponentId) -> Option<ScrollBox> {
        self.find_scroll_box(ui.name(sender)?)
    }

    /// O SegmentedControl deste form com o nome (`None` se não há um SegmentedControl com ele).
    pub fn find_segmented_control(&self, name: &str) -> Option<SegmentedControl> {
        match name {
            "segPeriod" => Some(self.segPeriod),
            "segGroup" => Some(self.segGroup),
            _ => None,
        }
    }

    /// O SegmentedControl que disparou o evento (`None` se o `sender` não é um SegmentedControl deste form).
    pub fn sender_as_segmented_control(&self, ui: &Ui, sender: ComponentId) -> Option<SegmentedControl> {
        self.find_segmented_control(ui.name(sender)?)
    }

    /// O Timer deste form com o nome (`None` se não há um Timer com ele).
    pub fn find_timer(&self, name: &str) -> Option<Timer> {
        match name {
            "tmrRefresh" => Some(self.tmrRefresh),
            _ => None,
        }
    }

    /// O Timer que disparou o evento (`None` se o `sender` não é um Timer deste form).
    pub fn sender_as_timer(&self, ui: &Ui, sender: ComponentId) -> Option<Timer> {
        self.find_timer(ui.name(sender)?)
    }
}
