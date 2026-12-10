## MODIFIED Requirements

### Requirement: Fixed packages
The code SHALL be able to import Python's standard library and the packages shipped with the
app's Python, including pandas, numpy, scipy, scikit-learn, statsmodels, openpyxl and matplotlib.
matplotlib SHALL draw without a display, and keep its configuration and font cache inside the
run's folder. The code SHALL NOT be able to install a package.

#### Scenario: Installing a package
- **WHEN** a job's code tries to install a package
- **THEN** the attempt fails, and no package is added

#### Scenario: A figure
- **WHEN** a job's code plots yield by site with matplotlib and saves `output/yield_by_site.png`
- **THEN** the run saves `yield_by_site.png`, with no window opened and nothing written outside
  the run's folder
