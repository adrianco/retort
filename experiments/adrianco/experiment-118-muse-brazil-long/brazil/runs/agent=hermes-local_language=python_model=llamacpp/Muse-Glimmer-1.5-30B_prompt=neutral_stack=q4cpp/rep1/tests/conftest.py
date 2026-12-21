import pytest

from brazil_soccer.data import SoccerData


@pytest.fixture(scope="session")
def data():
    """Given the match and player data is loaded from data/kaggle/."""
    return SoccerData.load("data/kaggle")
